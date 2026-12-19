use std::collections::HashSet;

use crate::model::{Habit, Task};

/// Unique key preventing duplicate local notifications for the same reminder window.
pub type ReminderKey = (i64, i64, i32, i32);

/// Returns habit reminders due right now (uses negative habit IDs in `ReminderKey` to avoid collision with tasks).
pub fn collect_due_habit_reminders(
    habits: &[Habit],
    today_epoch_day: i64,
    now_minutes: i32,
    fired: &mut HashSet<ReminderKey>,
) -> Vec<(i64, String)> {
    let mut due = Vec::new();
    for habit in habits {
        let (Some(h), Some(m)) = (habit.reminder_hour, habit.reminder_minute) else {
            continue;
        };
        let trigger_min = h * 60 + m;
        if trigger_min == now_minutes {
            let key = (-habit.id.abs(), today_epoch_day, trigger_min, 0);
            if fired.insert(key) {
                due.push((habit.id, habit.name.clone()));
            }
        }
    }
    due
}

/// Returns tasks with reminders due right now (within the current minute) that haven't fired yet.
pub fn collect_due_reminders(
    tasks: &[Task],
    today_epoch_day: i64,
    now_minutes: i32,
    fired: &mut HashSet<ReminderKey>,
) -> Vec<(i64, String, i32)> {
    let mut due = Vec::new();
    for task in tasks {
        if task.is_completed {
            continue;
        }
        let Some(day) = task.due_date_epoch_day else {
            continue;
        };
        let Some(time_min) = task.due_time_minutes else {
            continue;
        };
        if day != today_epoch_day {
            continue;
        }
        for offset in task.parsed_reminder_offsets() {
            let trigger_min = time_min - offset;
            if trigger_min == now_minutes {
                let key = (task.id, day, time_min, offset);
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
    use crate::model::{TaskPriority, TaskRecurrenceRule};

    #[test]
    fn fires_reminder_once_per_offset() {
        let task = Task {
            id: 7,
            title: "Meeting".into(),
            notes: String::new(),
            tags: String::new(),
            is_alarm: false,
            priority: TaskPriority::Medium,
            due_date_epoch_day: Some(100),
            due_time_minutes: Some(600), // 10:00
            duration_minutes: Some(30),
            reminder_offsets_minutes: "15,5".into(),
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
        };
        let mut fired = HashSet::new();
        let first = collect_due_reminders(std::slice::from_ref(&task), 100, 585, &mut fired);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].2, 15);
        let second = collect_due_reminders(&[task], 100, 585, &mut fired);
        assert!(second.is_empty());
    }
}
