use std::collections::HashSet;

use crate::data::db::Database;
use crate::data::sync::merge_snapshots;
use crate::domain::markdown::toggle_checklist_line;
use crate::domain::reminders::{collect_due_habit_reminders, collect_due_reminders, ReminderKey};
use crate::domain::search::search_all;
use crate::model::{
    FocusMode, FocusSession, Habit, HabitFrequencyType, HabitSection, Note, SmartFilter,
    SmartFilterDueWindow, Subtask, Task, TaskPriority, TaskRecurrenceRule,
};

fn sample_task(title: &str, due_day: Option<i64>, due_time: Option<i32>, sync_id: &str) -> Task {
    Task {
        id: 0,
        title: title.to_string(),
        notes: "integration notes".to_string(),
        tags: "work,rust".to_string(),
        is_alarm: false,
        priority: TaskPriority::High,
        due_date_epoch_day: due_day,
        due_time_minutes: due_time,
        duration_minutes: Some(45),
        reminder_offsets_minutes: "15,5".to_string(),
        estimated_pomodoros: Some(3),
        completed_pomodoros: 0,
        recurrence_rule: TaskRecurrenceRule::None,
        is_completed: false,
        completed_at_millis: None,
        created_at_millis: 1_000,
        sort_order: 0,
        sync_id: sync_id.to_string(),
        updated_at_millis: 1_000,
        deleted_at_millis: None,
    }
}

fn sample_habit(name: &str, sync_id: &str) -> Habit {
    Habit {
        id: 0,
        name: name.to_string(),
        frequency_type: HabitFrequencyType::Daily,
        days_mask: 0b111_1111,
        target_per_week: 7,
        reminder_hour: Some(9),
        reminder_minute: Some(30),
        created_at_millis: 1_000,
        section: HabitSection::Morning,
        start_epoch_day: Some(20_000),
        goal_days: Some(30),
        daily_target_count: 3,
        unit_label: "copos".to_string(),
        sync_id: sync_id.to_string(),
        updated_at_millis: 1_000,
        deleted_at_millis: None,
    }
}

#[test]
fn task_subtasks_toggle_and_count_end_to_end() {
    let mut db = Database::open_in_memory().expect("open in-memory db");
    let task_id = db
        .save_task(&sample_task(
            "Planejar sprint",
            Some(20_000),
            Some(600),
            "task-1",
        ))
        .expect("save task");

    let items = vec![
        Subtask {
            id: 0,
            task_id,
            title: "Revisar backlog".to_string(),
            is_completed: false,
            position: 0,
        },
        Subtask {
            id: 0,
            task_id,
            title: "Estimar tarefas".to_string(),
            is_completed: false,
            position: 1,
        },
        Subtask {
            id: 0,
            task_id,
            title: "Definir prioridades".to_string(),
            is_completed: false,
            position: 2,
        },
    ];
    db.replace_subtasks_for_task(task_id, &items)
        .expect("replace subtasks");

    let saved = db.get_all_subtasks().expect("load subtasks");
    assert_eq!(saved.len(), 3);
    db.set_subtask_completed(saved[0].id, true)
        .expect("complete first");
    db.set_subtask_completed(saved[2].id, true)
        .expect("complete third");

    let after = db.get_all_subtasks().expect("reload subtasks");
    let done = after.iter().filter(|s| s.is_completed).count();
    assert_eq!(done, 2);
    assert!(after[0].is_completed);
    assert!(!after[1].is_completed);
    assert!(after[2].is_completed);
}

#[test]
fn pomodoro_session_increments_linked_task_count_and_matches_search() {
    let db = Database::open_in_memory().expect("open in-memory db");
    let task_id = db
        .save_task(&sample_task(
            "Escrever docs",
            Some(20_000),
            None,
            "task-pomo",
        ))
        .expect("save task");

    let session = FocusSession {
        id: 0,
        task_id: Some(task_id),
        mode: FocusMode::Pomodoro,
        planned_seconds: 1500,
        net_focus_seconds: 1500,
        paused_seconds: 0,
        started_at_millis: 10_000,
        ended_at_millis: 1_510_000,
        is_completed: true,
    };
    db.save_focus_session(&session).expect("save session");
    db.increment_task_pomodoro(task_id)
        .expect("increment pomodoro");

    let tasks = db.get_all_tasks().expect("get tasks");
    assert_eq!(tasks[0].completed_pomodoros, 1);

    let sessions = db.get_all_focus_sessions().expect("get sessions");
    let results = search_all("rust", &tasks, &[], &[], &[], &sessions);
    assert_eq!(results.tasks.len(), 1, "task should match");
    assert_eq!(
        results.focus_sessions.len(),
        1,
        "linked session should match"
    );
}

#[test]
fn note_lifecycle_checklist_soft_delete_restore_and_permanent_delete() {
    let db = Database::open_in_memory().expect("open in-memory db");
    let note = Note {
        id: 0,
        title: "Checklist".to_string(),
        content: "# Lista\n- [ ] Comprar café\n- [ ] Estudar Rust".to_string(),
        tags: "pessoal".to_string(),
        is_pinned: false,
        is_locked: false,
        deleted_at_millis: None,
        created_at_millis: 1_000,
        updated_at_millis: 1_000,
        sync_id: "note-1".to_string(),
    };
    let note_id = db.save_note(&note).expect("save note");
    let mut loaded = db.get_all_notes().expect("get notes")[0].clone();

    loaded.content = toggle_checklist_line(&loaded.content, 1);
    assert!(loaded.content.contains("- [x] Comprar café"));
    loaded.deleted_at_millis = Some(2_000);
    loaded.updated_at_millis = 2_000;
    db.save_note(&loaded).expect("soft delete");
    assert!(db.get_all_notes().expect("get notes")[0]
        .deleted_at_millis
        .is_some());

    loaded.deleted_at_millis = None;
    loaded.updated_at_millis = 3_000;
    db.save_note(&loaded).expect("restore");
    assert!(db.get_all_notes().expect("get notes")[0]
        .deleted_at_millis
        .is_none());

    db.delete_note_permanently(note_id).expect("delete forever");
    assert!(db.get_all_notes().expect("get notes").is_empty());
}

#[test]
fn habit_progress_and_reminder_keys_do_not_collide_with_tasks() {
    let db = Database::open_in_memory().expect("open in-memory db");
    let mut task = sample_task("Reunião", Some(20_000), Some(570), "task-rem");
    task.reminder_offsets_minutes = "0".to_string();
    let task_id = db.save_task(&task).expect("save task");
    let habit_id = db
        .save_habit(&sample_habit("Beber água", "habit-rem"))
        .expect("save habit");
    assert_eq!(task_id, habit_id, "both start at id 1 in empty tables");

    db.set_habit_progress(habit_id, 20_000, 2)
        .expect("set progress 2");
    db.set_habit_progress(habit_id, 20_000, 3)
        .expect("set progress 3");
    let logs = db.get_all_habit_logs().expect("logs");
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].progress_count, 3);

    let tasks = db.get_all_tasks().expect("tasks");
    let habits = db.get_all_habits().expect("habits");
    let mut fired: HashSet<ReminderKey> = HashSet::new();

    // 09:30 = 570 minutes; pass empty logs so the uncompleted habit fires its reminder
    let due_tasks = collect_due_reminders(&tasks, 20_000, 570, &mut fired);
    let due_habits = collect_due_habit_reminders(&habits, &[], 20_000, 570, &mut fired);
    assert!(!due_tasks.is_empty());
    assert_eq!(due_habits.len(), 1);
    assert!(
        collect_due_habit_reminders(&habits, &[], 20_000, 570, &mut fired).is_empty(),
        "deduplicated on second tick"
    );
    // Completed habit must not fire on the same day
    let mut fired_done: HashSet<ReminderKey> = HashSet::new();
    assert!(collect_due_habit_reminders(&habits, &logs, 20_000, 570, &mut fired_done).is_empty());
}

#[test]
fn two_db_syncthing_lww_roundtrip_and_idempotency() {
    let local_db = Database::open_in_memory().expect("local db");
    let mut peer_db = Database::open_in_memory().expect("peer db");

    // Local has an older task with sync_id "shared-task"
    let mut old_task = sample_task("Versão antiga", Some(20_000), None, "shared-task");
    old_task.updated_at_millis = 1_000;
    local_db.save_task(&old_task).expect("save old task");

    // Peer has a newer version of the same task plus subtask & focus session
    let mut new_task = sample_task("Versão nova Android", Some(20_000), None, "shared-task");
    new_task.updated_at_millis = 5_000;
    let peer_tid = peer_db.save_task(&new_task).expect("save new task");
    peer_db
        .replace_subtasks_for_task(
            peer_tid,
            &[Subtask {
                id: 0,
                task_id: peer_tid,
                title: "Sub vinda do Android".to_string(),
                is_completed: true,
                position: 0,
            }],
        )
        .expect("save peer subtask");

    let local_snap = local_db.export_snapshot().expect("export local");
    let peer_snap = peer_db.export_snapshot().expect("export peer");

    let merged = merge_snapshots(&local_snap, &peer_snap);
    assert_eq!(merged.tasks.len(), 1);
    assert_eq!(merged.tasks[0].title, "Versão nova Android");
    assert_eq!(merged.subtasks.len(), 1);
    assert_eq!(merged.subtasks[0].task_id, merged.tasks[0].id);

    let merged_again = merge_snapshots(&merged, &peer_snap);
    assert_eq!(
        merged_again.tasks, merged.tasks,
        "second merge must be idempotent"
    );
    assert_eq!(
        merged_again.subtasks, merged.subtasks,
        "subtask merge must be idempotent"
    );
}

#[test]
fn backup_v7_snapshot_roundtrip_preserves_all_entities() {
    let mut src = Database::open_in_memory().expect("src db");
    let tid = src
        .save_task(&sample_task("Tarefa v7", Some(20_000), Some(540), "t-v7"))
        .expect("task");
    src.replace_subtasks_for_task(
        tid,
        &[Subtask {
            id: 0,
            task_id: tid,
            title: "Sub v7".to_string(),
            is_completed: true,
            position: 0,
        }],
    )
    .expect("subtask");
    src.save_note(&Note {
        id: 0,
        title: "Nota v7".to_string(),
        content: "Conteúdo".to_string(),
        tags: "sync".to_string(),
        is_pinned: true,
        is_locked: false,
        deleted_at_millis: None,
        created_at_millis: 1_000,
        updated_at_millis: 2_000,
        sync_id: "n-v7".to_string(),
    })
    .expect("note");
    let hid = src
        .save_habit(&sample_habit("Hábito v7", "h-v7"))
        .expect("habit");
    src.set_habit_progress(hid, 20_000, 2).expect("habit log");
    src.save_focus_session(&FocusSession {
        id: 0,
        task_id: Some(tid),
        mode: FocusMode::Pomodoro,
        planned_seconds: 1500,
        net_focus_seconds: 1500,
        paused_seconds: 0,
        started_at_millis: 100,
        ended_at_millis: 1600,
        is_completed: true,
    })
    .expect("focus session");
    src.save_smart_filter(&SmartFilter {
        id: 0,
        name: "Alta".to_string(),
        priority_level: Some(3),
        tag_filter: "work".to_string(),
        due_window: SmartFilterDueWindow::Today,
        created_at_millis: 500,
        sync_id: "sf-v7".to_string(),
        deleted_at_millis: None,
    })
    .expect("smart filter");

    let snap = src.export_snapshot().expect("export");
    let mut dst = Database::open_in_memory().expect("dst db");
    dst.import_snapshot(&snap).expect("import");

    assert_eq!(dst.get_all_tasks().unwrap().len(), 1);
    assert_eq!(dst.get_all_subtasks().unwrap().len(), 1);
    assert_eq!(dst.get_all_notes().unwrap().len(), 1);
    assert_eq!(dst.get_all_habits().unwrap().len(), 1);
    assert_eq!(dst.get_all_habit_logs().unwrap().len(), 1);
    assert_eq!(dst.get_all_focus_sessions().unwrap().len(), 1);
    assert_eq!(dst.get_all_smart_filters().unwrap().len(), 1);
}

#[test]
fn context_delete_task_and_habit_removes_related_records() {
    let mut db = Database::open_in_memory().expect("open db");
    let tid = db
        .save_task(&sample_task("Para excluir", Some(20_000), None, "t-del"))
        .expect("save task");
    db.replace_subtasks_for_task(
        tid,
        &[Subtask {
            id: 0,
            task_id: tid,
            title: "Sub".to_string(),
            is_completed: false,
            position: 0,
        }],
    )
    .expect("save subtask");
    assert_eq!(db.get_all_tasks().unwrap().len(), 1);
    assert_eq!(db.get_all_subtasks().unwrap().len(), 1);

    db.delete_task(tid).expect("delete task");
    assert!(db.get_all_tasks().unwrap().is_empty());
    assert!(db.get_all_subtasks().unwrap().is_empty());

    let hid = db
        .save_habit(&sample_habit("Hábito excluir", "h-del"))
        .expect("save habit");
    db.set_habit_progress(hid, 20_000, 1).expect("save log");
    assert_eq!(db.get_all_habits().unwrap().len(), 1);
    assert_eq!(db.get_all_habit_logs().unwrap().len(), 1);

    db.delete_habit(hid).expect("delete habit");
    assert!(db.get_all_habits().unwrap().is_empty());
    assert!(db.get_all_habit_logs().unwrap().is_empty());
}

#[test]
fn background_reminder_poll_fires_task_and_habit_once() {
    use crate::app::collect_due_notifications;

    let task = sample_task("Lembrete tarefa", Some(20_000), Some(600), "task-bg");
    let mut habit = sample_habit("Lembrete hábito", "habit-bg");
    habit.reminder_hour = Some(9);
    habit.reminder_minute = Some(45);

    let mut fired = HashSet::new();
    let first = collect_due_notifications(
        std::slice::from_ref(&task),
        std::slice::from_ref(&habit),
        &[],
        20_000,
        585,
        &mut fired,
    );
    assert_eq!(first.len(), 2, "task and habit reminders should fire");
    assert!(first
        .iter()
        .any(|(summary, body)| summary == "Lembrete tarefa" && body == "15 min"));
    assert!(first
        .iter()
        .any(|(summary, body)| summary == "Lembrete hábito" && body == "Tazk"));

    let second = collect_due_notifications(&[task], &[habit], &[], 20_000, 585, &mut fired);
    assert!(
        second.is_empty(),
        "already fired reminders must not fire twice"
    );
}

#[test]
fn soft_delete_tombstone_wins_in_lww_sync_and_stays_hidden_in_ui() {
    let local_db = Database::open_in_memory().expect("local db");
    let peer_db = Database::open_in_memory().expect("peer db");

    // Older active task on peer
    let mut old_task = sample_task("Tarefa antiga", Some(20_000), None, "tomb-1");
    old_task.updated_at_millis = 1_000;
    peer_db.save_task(&old_task).expect("save peer task");

    // Newer deleted tombstone on local
    let mut local_task = sample_task("Tarefa excluída", Some(20_000), None, "tomb-1");
    local_task.updated_at_millis = 2_000;
    let tid = local_db.save_task(&local_task).expect("save local task");
    local_db.soft_delete_task(tid).expect("soft delete task");
    assert!(
        local_db.get_all_tasks().unwrap().is_empty(),
        "UI query must hide tombstones"
    );

    let local_snap = local_db.export_snapshot().expect("export local");
    assert_eq!(local_snap.tasks.len(), 1, "export must include tombstones");
    assert!(local_snap.tasks[0].deleted_at_millis.is_some());

    let peer_snap = peer_db.export_snapshot().expect("export peer");
    let merged = merge_snapshots(&local_snap, &peer_snap);
    assert_eq!(merged.tasks.len(), 1);
    assert!(
        merged.tasks[0].deleted_at_millis.is_some(),
        "newer tombstone must not be resurrected by older peer"
    );
}

#[test]
fn snooze_task_schedule_handles_midnight_rollover() {
    use crate::app::snooze_task_schedule;

    assert_eq!(snooze_task_schedule(20_000, 600, 10), (20_000, 610));
    assert_eq!(snooze_task_schedule(20_000, 1435, 10), (20_001, 5));
}

#[test]
fn restore_task_and_habit_clear_tombstone() {
    let db = Database::open_in_memory().expect("open db");
    let tid = db
        .save_task(&sample_task(
            "Desfazer tarefa",
            Some(20_000),
            None,
            "undo-t",
        ))
        .expect("save task");
    db.soft_delete_task(tid).expect("soft delete task");
    assert!(db.get_all_tasks().unwrap().is_empty());
    db.restore_task(tid).expect("restore task");
    assert_eq!(db.get_all_tasks().unwrap().len(), 1);

    let hid = db
        .save_habit(&sample_habit("Desfazer hábito", "undo-h"))
        .expect("save habit");
    db.soft_delete_habit(hid).expect("soft delete habit");
    assert!(db.get_all_habits().unwrap().is_empty());
    db.restore_habit(hid).expect("restore habit");
    assert_eq!(db.get_all_habits().unwrap().len(), 1);
}
