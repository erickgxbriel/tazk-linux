use std::collections::HashSet;

use crate::domain::streaks::{completed_days_for_habit, is_scheduled_on};
use crate::model::{Habit, HabitLog, Task};

/// Minutes after a scheduled trigger during which a missed reminder still fires
/// (e.g. after short suspend or polling jitter) without flooding stale alerts.
pub const MAX_REMINDER_CATCHUP_MINUTES: i32 = 15;

/// Unique key preventing duplicate local notifications for the same reminder window.
pub type ReminderKey = (i64, i64, i32, i32);

/// Drops dedup keys older than yesterday so long-running tray sessions stay bounded.
pub fn prune_old_reminders(fired: &mut HashSet<ReminderKey>, today_epoch_day: i64) {
    fired.retain(|&(_id, day, _time_min, _offset)| day >= today_epoch_day - 1);
}

fn is_within_trigger_window(trigger_min: i32, now_minutes: i32) -> bool {
    trigger_min <= now_minutes && now_minutes - trigger_min <= MAX_REMINDER_CATCHUP_MINUTES
}

fn is_habit_active_on(habit: &Habit, today_epoch_day: i64) -> bool {
    if habit.deleted_at_millis.is_some() {
        return false;
    }
    if let Some(start) = habit.start_epoch_day {
        if today_epoch_day < start {
            return false;
        }
        if let Some(goal_days) = habit.goal_days {
            if goal_days > 0 && today_epoch_day >= start + i64::from(goal_days) {
                return false;
            }
        }
    }
    is_scheduled_on(habit, today_epoch_day)
}

/// Returns habit reminders due now (or within the catch-up window) for active,
/// scheduled, and not-yet-completed habits. Uses negative habit IDs in
/// `ReminderKey` to avoid collision with tasks.
pub fn collect_due_habit_reminders(
    habits: &[Habit],
    habit_logs: &[HabitLog],
    today_epoch_day: i64,
    now_minutes: i32,
    fired: &mut HashSet<ReminderKey>,
) -> Vec<(i64, String)> {
    let mut due = Vec::new();
    for habit in habits {
        let (Some(h), Some(m)) = (habit.reminder_hour, habit.reminder_minute) else {
            continue;
        };
        if !(0..24).contains(&h) || !(0..60).contains(&m) {
            continue;
        }
        if !is_habit_active_on(habit, today_epoch_day) {
            continue;
        }
        let completed = completed_days_for_habit(habit, habit_logs);
        if completed.contains(&today_epoch_day) {
            continue;
        }
        let trigger_min = h * 60 + m;
        if is_within_trigger_window(trigger_min, now_minutes) {
            let key = (-habit.id.abs(), today_epoch_day, trigger_min, 0);
            if fired.insert(key) {
                due.push((habit.id, habit.name.clone()));
            }
        }
    }
    due
}

/// Returns tasks with reminders due now (or within the catch-up window) that haven't fired yet.
/// Properly handles offsets crossing midnight (e.g. a 00:10 task with a 15-minute reminder).
pub fn collect_due_reminders(
    tasks: &[Task],
    today_epoch_day: i64,
    now_minutes: i32,
    fired: &mut HashSet<ReminderKey>,
) -> Vec<(i64, String, i32)> {
    let mut due = Vec::new();
    for task in tasks {
        if task.is_completed || task.deleted_at_millis.is_some() {
            continue;
        }
        let Some(day) = task.due_date_epoch_day else {
            continue;
        };
        let Some(time_min) = task.due_time_minutes else {
            continue;
        };
        for offset in task.parsed_reminder_offsets() {
            let raw_trigger = time_min - offset;
            let day_shift = i64::from(raw_trigger.div_euclid(1440));
            let trigger_day = day + day_shift;
            if trigger_day != today_epoch_day {
                continue;
            }
            let trigger_min = raw_trigger.rem_euclid(1440);
            if is_within_trigger_window(trigger_min, now_minutes) {
                let key = (task.id, trigger_day, time_min, offset);
                if fired.insert(key) {
                    due.push((task.id, task.title.clone(), offset));
                }
            }
        }
    }
    due
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{HabitFrequencyType, HabitSection, TaskPriority, TaskRecurrenceRule};

    fn sample_task(id: i64, day: i64, time_min: i32, offsets: &str) -> Task {
        Task {
            id,
            title: "Meeting".into(),
            notes: String::new(),
            tags: String::new(),
            is_alarm: false,
            priority: TaskPriority::Medium,
            due_date_epoch_day: Some(day),
            due_time_minutes: Some(time_min),
            duration_minutes: Some(30),
            reminder_offsets_minutes: offsets.into(),
            estimated_pomodoros: None,
            completed_pomodoros: 0,
            recurrence_rule: TaskRecurrenceRule::None,
            is_completed: false,
            completed_at_millis: None,
            created_at_millis: 0,
            sort_order: 0,
            sync_id: String::new(),
            updated_at_millis: 0,
            deleted_at_millis: None,
        }
    }

    fn sample_habit(id: i64, hour: i32, minute: i32) -> Habit {
        Habit {
            id,
            name: "Read".into(),
            frequency_type: HabitFrequencyType::Daily,
            days_mask: 0b111_1111,
            target_per_week: 7,
            reminder_hour: Some(hour),
            reminder_minute: Some(minute),
            created_at_millis: 0,
            section: HabitSection::Anytime,
            start_epoch_day: None,
            goal_days: None,
            daily_target_count: 1,
            unit_label: String::new(),
            sync_id: String::new(),
            updated_at_millis: 0,
            deleted_at_millis: None,
        }
    }

    #[test]
    fn fires_reminder_once_per_offset() {
        let task = sample_task(7, 100, 600, "15,5");
        let mut fired = HashSet::new();
        let first = collect_due_reminders(std::slice::from_ref(&task), 100, 585, &mut fired);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].2, 15);
        let second = collect_due_reminders(&[task], 100, 585, &mut fired);
        assert!(second.is_empty());
    }

    #[test]
    fn catches_up_missed_reminder_within_window_and_crosses_midnight() {
        let task = sample_task(8, 100, 600, "15");
        let mut fired = HashSet::new();
        // 5 min late (590 vs 585) should still fire
        let late = collect_due_reminders(std::slice::from_ref(&task), 100, 590, &mut fired);
        assert_eq!(late.len(), 1);
        // Too late (610 vs 585, 25 min late) should not fire
        let mut fired_stale = HashSet::new();
        let stale = collect_due_reminders(&[task], 100, 610, &mut fired_stale);
        assert!(stale.is_empty());

        // Task at 00:10 on day 101 with 15 min reminder fires on day 100 at 23:55 (1435)
        let midnight_task = sample_task(9, 101, 10, "15");
        let mut fired_midnight = HashSet::new();
        let prev_day = collect_due_reminders(&[midnight_task], 100, 1435, &mut fired_midnight);
        assert_eq!(prev_day.len(), 1);
    }

    #[test]
    fn habit_reminder_respects_schedule_and_completion() {
        // 1970-01-05 is Monday (epoch day = 4). Bit 0 = Monday only.
        let mut habit = sample_habit(3, 9, 0);
        habit.frequency_type = HabitFrequencyType::SpecificDays;
        habit.days_mask = 1;

        let mut fired = HashSet::new();
        // Tuesday (epoch day = 5): not scheduled -> must not fire
        assert!(
            collect_due_habit_reminders(std::slice::from_ref(&habit), &[], 5, 540, &mut fired)
                .is_empty()
        );

        // Monday (epoch day = 4), already completed -> must not fire
        let logs = vec![HabitLog {
            id: 1,
            habit_id: 3,
            epoch_day: 4,
            completed_at_millis: 0,
            progress_count: 1,
        }];
        assert!(collect_due_habit_reminders(
            std::slice::from_ref(&habit),
            &logs,
            4,
            540,
            &mut fired
        )
        .is_empty());

        // Monday (epoch day = 4), not completed -> fires once
        let due = collect_due_habit_reminders(&[habit], &[], 4, 542, &mut fired);
        assert_eq!(due.len(), 1);
    }

    #[test]
    fn prunes_old_reminder_keys() {
        let mut fired = HashSet::new();
        fired.insert((1, 98, 500, 0));
        fired.insert((2, 99, 500, 0));
        fired.insert((3, 100, 500, 0));
        prune_old_reminders(&mut fired, 100);
        assert_eq!(fired.len(), 2);
        assert!(!fired.contains(&(1, 98, 500, 0)));
    }
}
