use crate::model::TaskRecurrenceRule;
use chrono::{Datelike, Days, Months, NaiveDate, TimeDelta, Weekday};

pub fn epoch_day_to_date(epoch_day: i64) -> NaiveDate {
    let unix_epoch = NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch");
    TimeDelta::try_days(epoch_day)
        .and_then(|delta| unix_epoch.checked_add_signed(delta))
        .unwrap_or(if epoch_day < 0 {
            NaiveDate::MIN
        } else {
            NaiveDate::MAX
        })
}

pub fn date_to_epoch_day(date: NaiveDate) -> i64 {
    let unix_epoch = NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch");
    (date - unix_epoch).num_days()
}

pub fn today_epoch_day() -> i64 {
    date_to_epoch_day(chrono::Local::now().date_naive())
}

pub fn next_due_epoch_day(current_epoch_day: i64, rule: TaskRecurrenceRule) -> Option<i64> {
    let date = epoch_day_to_date(current_epoch_day);
    let next = match rule {
        TaskRecurrenceRule::None => return None,
        TaskRecurrenceRule::Daily => date + Days::new(1),
        TaskRecurrenceRule::Weekdays => {
            let mut candidate = date + Days::new(1);
            while matches!(candidate.weekday(), Weekday::Sat | Weekday::Sun) {
                candidate = candidate + Days::new(1);
            }
            candidate
        }
        TaskRecurrenceRule::Weekly => date + Days::new(7),
        TaskRecurrenceRule::Monthly => date.checked_add_months(Months::new(1))?,
    };
    Some(date_to_epoch_day(next))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_all_recurrence_rules() {
        // 2026-12-04 is Friday
        let fri = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        let fri_epoch = date_to_epoch_day(fri);

        assert_eq!(
            next_due_epoch_day(fri_epoch, TaskRecurrenceRule::None),
            None
        );
        assert_eq!(
            epoch_day_to_date(next_due_epoch_day(fri_epoch, TaskRecurrenceRule::Daily).unwrap()),
            NaiveDate::from_ymd_opt(2026, 12, 5).unwrap()
        );
        // Friday -> Monday for Weekdays
        assert_eq!(
            epoch_day_to_date(next_due_epoch_day(fri_epoch, TaskRecurrenceRule::Weekdays).unwrap()),
            NaiveDate::from_ymd_opt(2026, 12, 7).unwrap()
        );
        assert_eq!(
            epoch_day_to_date(next_due_epoch_day(fri_epoch, TaskRecurrenceRule::Weekly).unwrap()),
            NaiveDate::from_ymd_opt(2026, 12, 11).unwrap()
        );
        // Monthly clamps Jan 31 -> Feb 28 safely
        let jan31 = date_to_epoch_day(NaiveDate::from_ymd_opt(2026, 1, 31).unwrap());
        assert_eq!(
            epoch_day_to_date(next_due_epoch_day(jan31, TaskRecurrenceRule::Monthly).unwrap()),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );
    }
}
