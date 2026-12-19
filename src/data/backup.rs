use crate::model::BackupSnapshot;

pub fn to_json(snapshot: &BackupSnapshot) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(snapshot)
}

pub fn from_json(json: &str) -> Result<BackupSnapshot, serde_json::Error> {
    serde_json::from_str(json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        FocusMode, FocusSession, Habit, HabitFrequencyType, HabitLog, HabitSection, Subtask, Task,
        TaskPriority, TaskRecurrenceRule,
    };

    #[test]
    fn round_trip_v2_matches_android_json_contract() {
        let snapshot = BackupSnapshot {
            version: 2,
            exported_at_millis: 1_700_000_000_000,
            tasks: vec![Task {
                id: 1,
                title: "Estudar Rust".into(),
                notes: "Capítulos 1 a 3".into(),
                tags: String::new(),
                is_alarm: false,
                priority: TaskPriority::High,
                due_date_epoch_day: Some(20_000),
                due_time_minutes: Some(540),
                duration_minutes: None,
                reminder_offsets_minutes: String::new(),
                estimated_pomodoros: None,
                completed_pomodoros: 0,
                recurrence_rule: TaskRecurrenceRule::Weekdays,
                is_completed: false,
                completed_at_millis: None,
                created_at_millis: 1_699_999_000_000,
                sort_order: 0,
                sync_id: String::new(),
                updated_at_millis: 0,
                deleted_at_millis: None,
            }],
            subtasks: vec![Subtask {
                id: 10,
                task_id: 1,
                title: "Ler Ownership".into(),
                is_completed: true,
                position: 0,
            }],
            notes: vec![],
            focus_sessions: vec![FocusSession {
                id: 5,
                task_id: Some(1),
                mode: FocusMode::Pomodoro,
                planned_seconds: 1500,
                net_focus_seconds: 1500,
                paused_seconds: 0,
                started_at_millis: 1_699_999_100_000,
                ended_at_millis: 1_700_000_600_000,
                is_completed: true,
            }],
            habits: vec![Habit {
                id: 2,
                name: "Água 2L".into(),
                frequency_type: HabitFrequencyType::SpecificDays,
                days_mask: 0b001_1111,
                target_per_week: 5,
                reminder_hour: Some(9),
                reminder_minute: Some(30),
                created_at_millis: 1_699_000_000_000,
                section: HabitSection::Anytime,
                start_epoch_day: None,
                goal_days: None,
                daily_target_count: 1,
                unit_label: String::new(),
                sync_id: String::new(),
                updated_at_millis: 0,
                deleted_at_millis: None,
            }],
            habit_logs: vec![HabitLog {
                id: 3,
                habit_id: 2,
                epoch_day: 20_000,
                completed_at_millis: 1_700_000_123_000,
                progress_count: 1,
            }],
            smart_filters: vec![],
        };

        let json = to_json(&snapshot).expect("serialize");
        assert!(json.contains("\"priority\": 3"));
        assert!(json.contains("\"recurrenceRule\": \"WEEKDAYS\""));
        assert!(json.contains("\"dueDateEpochDay\": 20000"));
        assert!(json.contains("\"focusSessions\""));
        assert!(json.contains("\"habitLogs\""));

        let parsed = from_json(&json).expect("deserialize");
        assert_eq!(parsed, snapshot);
    }

    #[test]
    fn imports_android_v1_backup_without_notes_or_subtasks() {
        let v1_json = r#"{
          "version": 1,
          "exportedAtMillis": 1700000000000,
          "tasks": [
            {
              "id": 7,
              "title": "Legacy Task",
              "priority": 2,
              "dueDateEpochDay": null,
              "dueTimeMinutes": null,
              "recurrenceRule": "DAILY",
              "isCompleted": false,
              "completedAtMillis": null,
              "createdAtMillis": 1699999000000
            }
          ],
          "focusSessions": [],
          "habits": [],
          "habitLogs": []
        }"#;

        let parsed = from_json(v1_json).expect("deserialize v1");
        assert_eq!(parsed.version, 1);
        assert_eq!(parsed.tasks.len(), 1);
        assert_eq!(parsed.tasks[0].title, "Legacy Task");
        assert_eq!(parsed.tasks[0].notes, "");
        assert_eq!(parsed.tasks[0].priority, TaskPriority::Medium);
        assert_eq!(parsed.tasks[0].recurrence_rule, TaskRecurrenceRule::Daily);
        assert!(parsed.subtasks.is_empty());
    }
}
