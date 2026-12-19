use proptest::prelude::*;

use crate::data::sync::merge_snapshots;
use crate::domain::markdown::{parse_inline_spans, parse_markdown_blocks, toggle_checklist_line};
use crate::model::{
    BackupSnapshot, FocusMode, FocusSession, Habit, HabitFrequencyType, HabitLog, HabitSection,
    Note, SmartFilter, SmartFilterDueWindow, Subtask, Task, TaskPriority, TaskRecurrenceRule,
};

fn make_task(sync_id: &str, title: String, updated_at_millis: i64) -> Task {
    Task {
        id: 1,
        title,
        notes: String::new(),
        tags: String::new(),
        is_alarm: false,
        priority: TaskPriority::None,
        due_date_epoch_day: None,
        due_time_minutes: None,
        duration_minutes: None,
        reminder_offsets_minutes: String::new(),
        estimated_pomodoros: None,
        completed_pomodoros: 0,
        recurrence_rule: TaskRecurrenceRule::None,
        is_completed: false,
        completed_at_millis: None,
        created_at_millis: 1_000,
        sort_order: 0,
        sync_id: sync_id.to_string(),
        updated_at_millis,
        deleted_at_millis: None,
    }
}

proptest! {
    #[test]
    fn markdown_parser_never_panics_on_arbitrary_unicode(input in "\\PC*", idx in 0usize..50) {
        let _ = parse_markdown_blocks(&input);
        let _ = parse_inline_spans(&input);
        let toggled = toggle_checklist_line(&input, idx);
        let _ = parse_markdown_blocks(&toggled);
    }

    #[test]
    fn note_lines_roundtrip_never_loses_content(input in "[^\r]{0,200}") {
        let lines = crate::app::TazkApp::note_lines_mut_helper(&input);
        prop_assert_eq!(lines.join("\n"), input);
    }

    #[test]
    fn syncthing_lww_merge_is_idempotent_and_latest_wins(
        local_title in "[a-zA-Z0-9 áéíóúç]{0,40}",
        peer_title in "[a-zA-Z0-9 áéíóúç]{0,40}",
        local_ts in 1i64..1_000_000,
        peer_ts in 1i64..1_000_000,
    ) {
        let local = BackupSnapshot {
            version: 7,
            exported_at_millis: local_ts,
            tasks: vec![make_task("same-id", local_title.clone(), local_ts)],
            subtasks: vec![],
            notes: vec![],
            focus_sessions: vec![],
            habits: vec![],
            habit_logs: vec![],
            smart_filters: vec![],
        };
        let peer = BackupSnapshot {
            version: 7,
            exported_at_millis: peer_ts,
            tasks: vec![make_task("same-id", peer_title.clone(), peer_ts)],
            subtasks: vec![],
            notes: vec![],
            focus_sessions: vec![],
            habits: vec![],
            habit_logs: vec![],
            smart_filters: vec![],
        };

        let merged = merge_snapshots(&local, &peer);
        prop_assert_eq!(merged.tasks.len(), 1);
        if peer_ts > local_ts {
            prop_assert_eq!(&merged.tasks[0].title, &peer_title);
        } else if local_ts > peer_ts {
            prop_assert_eq!(&merged.tasks[0].title, &local_title);
        } else {
            // Equal timestamps must resolve via a symmetric deterministic tie-break.
            let reversed = merge_snapshots(&peer, &local);
            prop_assert_eq!(&merged.tasks[0].title, &reversed.tasks[0].title);
        }

        let merged_twice = merge_snapshots(&merged, &peer);
        prop_assert_eq!(merged_twice.tasks, merged.tasks);
    }
}

#[test]
fn backup_v7_json_contract_snapshot() {
    let snapshot = BackupSnapshot {
        version: 7,
        exported_at_millis: 1_700_000_000_000,
        tasks: vec![Task {
            id: 1,
            title: "Contrato Android".to_string(),
            notes: "Verificar camelCase".to_string(),
            tags: "work,sync".to_string(),
            is_alarm: true,
            priority: TaskPriority::High,
            due_date_epoch_day: Some(20_000),
            due_time_minutes: Some(540),
            duration_minutes: Some(30),
            reminder_offsets_minutes: "15,5".to_string(),
            estimated_pomodoros: Some(2),
            completed_pomodoros: 1,
            recurrence_rule: TaskRecurrenceRule::Daily,
            is_completed: false,
            completed_at_millis: None,
            created_at_millis: 1_700_000_000_000,
            sort_order: 0,
            sync_id: "task-uuid-1".to_string(),
            updated_at_millis: 1_700_000_001_000,
            deleted_at_millis: None,
        }],
        subtasks: vec![Subtask {
            id: 1,
            task_id: 1,
            title: "Validar campos".to_string(),
            is_completed: true,
            position: 0,
        }],
        notes: vec![Note {
            id: 1,
            title: "Nota".to_string(),
            content: "- [x] Ok".to_string(),
            tags: "docs".to_string(),
            is_pinned: true,
            is_locked: false,
            deleted_at_millis: None,
            created_at_millis: 1_700_000_000_000,
            updated_at_millis: 1_700_000_002_000,
            sync_id: "note-uuid-1".to_string(),
        }],
        focus_sessions: vec![FocusSession {
            id: 1,
            task_id: Some(1),
            mode: FocusMode::Pomodoro,
            planned_seconds: 1500,
            net_focus_seconds: 1500,
            paused_seconds: 0,
            started_at_millis: 1_700_000_000_000,
            ended_at_millis: 1_700_001_500_000,
            is_completed: true,
        }],
        habits: vec![Habit {
            id: 1,
            name: "Água".to_string(),
            frequency_type: HabitFrequencyType::Daily,
            days_mask: 127,
            target_per_week: 7,
            reminder_hour: Some(9),
            reminder_minute: Some(30),
            created_at_millis: 1_700_000_000_000,
            section: HabitSection::Morning,
            start_epoch_day: Some(20_000),
            goal_days: Some(30),
            daily_target_count: 8,
            unit_label: "copos".to_string(),
            sync_id: "habit-uuid-1".to_string(),
            updated_at_millis: 1_700_000_003_000,
            deleted_at_millis: None,
        }],
        habit_logs: vec![HabitLog {
            id: 1,
            habit_id: 1,
            epoch_day: 20_000,
            completed_at_millis: 1_700_000_004_000,
            progress_count: 5,
        }],
        smart_filters: vec![SmartFilter {
            id: 1,
            name: "Urgentes".to_string(),
            priority_level: Some(3),
            tag_filter: "work".to_string(),
            due_window: SmartFilterDueWindow::Today,
            created_at_millis: 1_700_000_000_000,
            sync_id: "sf-uuid-1".to_string(),
            deleted_at_millis: None,
        }],
    };

    insta::assert_json_snapshot!("backup_v7_contract", snapshot);
}
