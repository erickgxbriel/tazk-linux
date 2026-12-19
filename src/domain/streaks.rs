use crate::domain::recurrence::epoch_day_to_date;
use crate::model::{Habit, HabitFrequencyType, HabitLog};
use chrono::Datelike;
use std::collections::HashSet;

/// Days where the habit fully met its `daily_target_count` (partial progress does not count).
pub fn completed_days_for_habit(habit: &Habit, habit_logs: &[HabitLog]) -> HashSet<i64> {
    let target = habit.daily_target_count.max(1);
    habit_logs
        .iter()
        .filter(|l| l.habit_id == habit.id && l.progress_count >= target)
        .map(|l| l.epoch_day)
        .collect()
}

pub fn is_scheduled_on(habit: &Habit, epoch_day: i64) -> bool {
    match habit.frequency_type {
        HabitFrequencyType::Daily | HabitFrequencyType::XPerWeek => true,
        HabitFrequencyType::SpecificDays => {
            let weekday_idx = epoch_day_to_date(epoch_day)
                .weekday()
                .num_days_from_monday(); // 0 = Mon .. 6 = Sun
            (habit.days_mask & (1 << weekday_idx)) != 0
        }
    }
}

pub fn calculate_streak(
    habit: &Habit,
    completed_days: &HashSet<i64>,
    today_epoch_day: i64,
) -> i32 {
    match habit.frequency_type {
        HabitFrequencyType::Daily => {
            let mut streak = 0;
            let mut day = if completed_days.contains(&today_epoch_day) {
                today_epoch_day
            } else {
                today_epoch_day - 1
            };
            while completed_days.contains(&day) {
                streak += 1;
                day -= 1;
            }
            streak
        }
        HabitFrequencyType::SpecificDays => {
            if (habit.days_mask & 0b111_1111) == 0 {
                return 0;
            }
            let mut streak = 0;
            let mut cursor = today_epoch_day;
            // Start from today if completed, otherwise allow today to still be pending
            if is_scheduled_on(habit, cursor) && !completed_days.contains(&cursor) {
                cursor -= 1;
            }
            for _ in 0..3650 {
                if is_scheduled_on(habit, cursor) {
                    if completed_days.contains(&cursor) {
                        streak += 1;
                    } else {
                        break;
                    }
                }
                cursor -= 1;
            }
            streak
        }
        HabitFrequencyType::XPerWeek => {
            let target = habit.target_per_week.max(1);
            let today_date = epoch_day_to_date(today_epoch_day);
            let days_from_mon = today_date.weekday().num_days_from_monday() as i64;
            let current_week_start = today_epoch_day - days_from_mon;

            let count_week = |week_start: i64| -> i32 {
                (0..7)
                    .filter(|offset| completed_days.contains(&(week_start + offset)))
                    .count() as i32
            };

            let mut streak_weeks = 0;
            if count_week(current_week_start) >= target {
                streak_weeks += 1;
            }
            let mut week_cursor = current_week_start - 7;
            for _ in 0..520 {
                if count_week(week_cursor) >= target {
                    streak_weeks += 1;
                    week_cursor -= 7;
                } else {
                    break;
                }
            }
            streak_weeks
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_and_specific_days_streaks() {
        let daily = Habit {
            id: 1,
            name: "Ler".into(),
            frequency_type: HabitFrequencyType::Daily,
            days_mask: 0b111_1111,
            target_per_week: 7,
            reminder_hour: None,
            reminder_minute: None,
            created_at_millis: 0,
            section: crate::model::HabitSection::Anytime,
            start_epoch_day: None,
            goal_days: None,
            daily_target_count: 1,
            unit_label: String::new(),
            sync_id: String::new(),
            updated_at_millis: 0,
            deleted_at_millis: None,
        };
        let done: HashSet<i64> = [98, 99, 100].into_iter().collect();
        assert_eq!(calculate_streak(&daily, &done, 100), 3);
        assert_eq!(calculate_streak(&daily, &done, 101), 3);
        assert_eq!(calculate_streak(&daily, &done, 102), 0);

        // Only Mondays (bit 0). 1970-01-05 is Monday (epochDay = 4), +7 = 11, +7 = 18
        let mon_only = Habit {
            frequency_type: HabitFrequencyType::SpecificDays,
            days_mask: 1,
            ..daily
        };
        let mon_done: HashSet<i64> = [4, 11, 18].into_iter().collect();
        assert_eq!(calculate_streak(&mon_only, &mon_done, 18), 3);
        assert_eq!(calculate_streak(&mon_only, &mon_done, 20), 3);
    }
}
