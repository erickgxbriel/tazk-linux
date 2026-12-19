use crate::model::{SmartFilter, SmartFilterDueWindow, Task};

/// Evaluates whether `task` satisfies every active rule in `filter`.
pub fn matches_smart_filter(task: &Task, filter: &SmartFilter, today_epoch_day: i64) -> bool {
    if task.is_completed {
        return false;
    }

    if let Some(level) = filter.priority_level {
        if task.priority.level() != level {
            return false;
        }
    }

    let tag_q = filter.tag_filter.trim().to_lowercase();
    if !tag_q.is_empty() {
        let matches_tag = task
            .tags
            .split(',')
            .any(|t| t.trim().to_lowercase() == tag_q);
        if !matches_tag {
            return false;
        }
    }

    match filter.due_window {
        SmartFilterDueWindow::Any => true,
        SmartFilterDueWindow::Overdue => task
            .due_date_epoch_day
            .is_some_and(|d| d < today_epoch_day),
        SmartFilterDueWindow::Today => task
            .due_date_epoch_day
            .is_some_and(|d| d == today_epoch_day),
        SmartFilterDueWindow::Upcoming => task
            .due_date_epoch_day
            .is_some_and(|d| d > today_epoch_day),
        SmartFilterDueWindow::NoDate => task.due_date_epoch_day.is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{TaskPriority, TaskRecurrenceRule};

    fn sample_task(priority: TaskPriority, tags: &str, due: Option<i64>) -> Task {
        Task {
            id: 1,
            title: "Test".into(),
            notes: String::new(),
            tags: tags.into(),
            is_alarm: false,
            priority,
            due_date_epoch_day: due,
            due_time_minutes: None,
            duration_minutes: None,
            reminder_offsets_minutes: String::new(),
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

    #[test]
    fn evaluates_priority_tag_and_due_window() {
        let sf = SmartFilter {
            id: 1,
            name: "Urgent Work".into(),
            priority_level: Some(3),
            tag_filter: "work".into(),
            due_window: SmartFilterDueWindow::Today,
            created_at_millis: 0,
            sync_id: String::new(),
            deleted_at_millis: None,
        };
        let t_ok = sample_task(TaskPriority::High, "work, focus", Some(100));
        let t_wrong_day = sample_task(TaskPriority::High, "work", Some(101));
        let t_wrong_tag = sample_task(TaskPriority::High, "home", Some(100));
        assert!(matches_smart_filter(&t_ok, &sf, 100));
        assert!(!matches_smart_filter(&t_wrong_day, &sf, 100));
        assert!(!matches_smart_filter(&t_wrong_tag, &sf, 100));
    }
}
