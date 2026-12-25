use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use crate::data::backup;
use crate::model::{
    BackupSnapshot, FocusSession, Habit, HabitLog, Note, SmartFilter, Subtask, Task,
};

pub const LINUX_SYNC_FILE: &str = "tazk-linux.json";

/// Merges a peer snapshot into `local` using conflict-free Last-Write-Wins (`sync_id` + `updated_at_millis`).
/// Remaps foreign keys (`task_id`, `habit_id`) for `subtasks`, `focus_sessions`, and `habit_logs`
/// so cross-device relationships stay consistent without SQLite ID collisions.
pub fn merge_snapshots(local: &BackupSnapshot, peer: &BackupSnapshot) -> BackupSnapshot {
    let (tasks, peer_task_id_map) = merge_tasks(&local.tasks, &peer.tasks);
    let notes = merge_notes(&local.notes, &peer.notes);
    let (habits, peer_habit_id_map) = merge_habits(&local.habits, &peer.habits);
    let smart_filters = merge_smart_filters(&local.smart_filters, &peer.smart_filters);
    let subtasks = merge_subtasks(&local.subtasks, &peer.subtasks, &peer_task_id_map);
    let focus_sessions = merge_focus_sessions(
        &local.focus_sessions,
        &peer.focus_sessions,
        &peer_task_id_map,
    );
    let habit_logs = merge_habit_logs(&local.habit_logs, &peer.habit_logs, &peer_habit_id_map);

    BackupSnapshot {
        version: local.version.max(peer.version).max(7),
        exported_at_millis: local.exported_at_millis.max(peer.exported_at_millis),
        tasks,
        subtasks,
        notes,
        focus_sessions,
        habits,
        habit_logs,
        smart_filters,
    }
}

fn task_key(t: &Task) -> String {
    if !t.sync_id.is_empty() {
        t.sync_id.clone()
    } else {
        format!("legacy-task-{}", t.id)
    }
}

fn note_key(n: &Note) -> String {
    if !n.sync_id.is_empty() {
        n.sync_id.clone()
    } else {
        format!("legacy-note-{}", n.id)
    }
}

fn habit_key(h: &Habit) -> String {
    if !h.sync_id.is_empty() {
        h.sync_id.clone()
    } else {
        format!("legacy-habit-{}", h.id)
    }
}

fn sf_key(sf: &SmartFilter) -> String {
    if !sf.sync_id.is_empty() {
        sf.sync_id.clone()
    } else {
        format!("legacy-sf-{}", sf.id)
    }
}

fn lww_existing_wins(
    existing_updated: i64,
    peer_updated: i64,
    existing_tie_key: impl FnOnce() -> String,
    peer_tie_key: impl FnOnce() -> String,
) -> bool {
    if existing_updated != peer_updated {
        existing_updated > peer_updated
    } else {
        existing_tie_key() >= peer_tie_key()
    }
}

fn task_tie_key(task: &Task) -> String {
    let mut normalized = task.clone();
    normalized.id = 0;
    serde_json::to_string(&normalized).unwrap_or_default()
}

fn note_tie_key(note: &Note) -> String {
    let mut normalized = note.clone();
    normalized.id = 0;
    serde_json::to_string(&normalized).unwrap_or_default()
}

fn habit_tie_key(habit: &Habit) -> String {
    let mut normalized = habit.clone();
    normalized.id = 0;
    serde_json::to_string(&normalized).unwrap_or_default()
}

fn merge_tasks(local: &[Task], peer: &[Task]) -> (Vec<Task>, HashMap<i64, i64>) {
    let mut map: HashMap<String, Task> = HashMap::new();
    let mut peer_id_map: HashMap<i64, i64> = HashMap::new();
    let mut next_id: i64 = local.iter().map(|t| t.id).max().unwrap_or(0) + 1;

    for t in local {
        map.insert(task_key(t), t.clone());
    }
    for p in peer {
        let key = task_key(p);
        match map.get(&key) {
            Some(existing)
                if lww_existing_wins(
                    existing.updated_at_millis,
                    p.updated_at_millis,
                    || task_tie_key(existing),
                    || task_tie_key(p),
                ) =>
            {
                peer_id_map.insert(p.id, existing.id);
            }
            Some(existing) => {
                let mut updated = p.clone();
                updated.id = existing.id;
                updated.sync_id = key.clone();
                peer_id_map.insert(p.id, existing.id);
                map.insert(key, updated);
            }
            None => {
                let new_id = next_id;
                next_id += 1;
                let mut inserted = p.clone();
                inserted.id = new_id;
                inserted.sync_id = key.clone();
                peer_id_map.insert(p.id, new_id);
                map.insert(key, inserted);
            }
        }
    }
    let mut out: Vec<Task> = map.into_values().collect();
    out.sort_by_key(|t| (t.is_completed, t.sort_order, t.id));
    (out, peer_id_map)
}

fn merge_subtasks(
    local: &[Subtask],
    peer: &[Subtask],
    peer_task_id_map: &HashMap<i64, i64>,
) -> Vec<Subtask> {
    let mut out: Vec<Subtask> = local.to_vec();
    let mut seen: HashMap<(i64, String), usize> = local
        .iter()
        .enumerate()
        .map(|(i, st)| ((st.task_id, st.title.trim().to_lowercase()), i))
        .collect();
    let mut next_id: i64 = local.iter().map(|st| st.id).max().unwrap_or(0) + 1;

    for p in peer {
        let Some(&mapped_task_id) = peer_task_id_map.get(&p.task_id) else {
            continue;
        };
        let key = (mapped_task_id, p.title.trim().to_lowercase());
        if let Some(&idx) = seen.get(&key) {
            if p.is_completed {
                out[idx].is_completed = true;
            }
        } else {
            let mut inserted = p.clone();
            inserted.id = next_id;
            next_id += 1;
            inserted.task_id = mapped_task_id;
            seen.insert(key, out.len());
            out.push(inserted);
        }
    }
    out.sort_by_key(|st| (st.task_id, st.position, st.id));
    out
}

fn merge_focus_sessions(
    local: &[FocusSession],
    peer: &[FocusSession],
    peer_task_id_map: &HashMap<i64, i64>,
) -> Vec<FocusSession> {
    let mut out: Vec<FocusSession> = local.to_vec();
    let mut seen: HashSet<(i64, i64, i32)> = local
        .iter()
        .map(|s| (s.started_at_millis, s.ended_at_millis, s.net_focus_seconds))
        .collect();
    let mut next_id: i64 = local.iter().map(|s| s.id).max().unwrap_or(0) + 1;

    for p in peer {
        let key = (p.started_at_millis, p.ended_at_millis, p.net_focus_seconds);
        if seen.insert(key) {
            let mut inserted = p.clone();
            inserted.id = next_id;
            next_id += 1;
            inserted.task_id = p.task_id.and_then(|id| peer_task_id_map.get(&id).copied());
            out.push(inserted);
        }
    }
    out.sort_by_key(|session| std::cmp::Reverse(session.ended_at_millis));
    out
}

fn merge_notes(local: &[Note], peer: &[Note]) -> Vec<Note> {
    let mut map: HashMap<String, Note> = HashMap::new();
    let mut next_id: i64 = local.iter().map(|n| n.id).max().unwrap_or(0) + 1;

    for n in local {
        map.insert(note_key(n), n.clone());
    }
    for p in peer {
        let key = note_key(p);
        match map.get(&key) {
            Some(existing)
                if lww_existing_wins(
                    existing.updated_at_millis,
                    p.updated_at_millis,
                    || note_tie_key(existing),
                    || note_tie_key(p),
                ) => {}
            Some(existing) => {
                let mut updated = p.clone();
                updated.id = existing.id;
                updated.sync_id = key.clone();
                map.insert(key, updated);
            }
            None => {
                let mut inserted = p.clone();
                inserted.id = next_id;
                next_id += 1;
                inserted.sync_id = key.clone();
                map.insert(key, inserted);
            }
        }
    }
    let mut out: Vec<Note> = map.into_values().collect();
    out.sort_by(|a, b| {
        b.is_pinned
            .cmp(&a.is_pinned)
            .then_with(|| b.updated_at_millis.cmp(&a.updated_at_millis))
    });
    out
}

fn merge_habits(local: &[Habit], peer: &[Habit]) -> (Vec<Habit>, HashMap<i64, i64>) {
    let mut map: HashMap<String, Habit> = HashMap::new();
    let mut peer_id_map: HashMap<i64, i64> = HashMap::new();
    let mut next_id: i64 = local.iter().map(|h| h.id).max().unwrap_or(0) + 1;

    for h in local {
        map.insert(habit_key(h), h.clone());
    }
    for p in peer {
        let key = habit_key(p);
        match map.get(&key) {
            Some(existing)
                if lww_existing_wins(
                    existing.updated_at_millis,
                    p.updated_at_millis,
                    || habit_tie_key(existing),
                    || habit_tie_key(p),
                ) =>
            {
                peer_id_map.insert(p.id, existing.id);
            }
            Some(existing) => {
                let mut updated = p.clone();
                updated.id = existing.id;
                updated.sync_id = key.clone();
                peer_id_map.insert(p.id, existing.id);
                map.insert(key, updated);
            }
            None => {
                let new_id = next_id;
                next_id += 1;
                let mut inserted = p.clone();
                inserted.id = new_id;
                inserted.sync_id = key.clone();
                peer_id_map.insert(p.id, new_id);
                map.insert(key, inserted);
            }
        }
    }
    let mut out: Vec<Habit> = map.into_values().collect();
    out.sort_by_key(|h| h.id);
    (out, peer_id_map)
}

fn merge_habit_logs(
    local: &[HabitLog],
    peer: &[HabitLog],
    peer_habit_id_map: &HashMap<i64, i64>,
) -> Vec<HabitLog> {
    let mut map: HashMap<(i64, i64), HabitLog> = HashMap::new();
    let mut next_id: i64 = local.iter().map(|l| l.id).max().unwrap_or(0) + 1;

    for l in local {
        map.insert((l.habit_id, l.epoch_day), l.clone());
    }
    for p in peer {
        let Some(&mapped_habit_id) = peer_habit_id_map.get(&p.habit_id) else {
            continue;
        };
        let key = (mapped_habit_id, p.epoch_day);
        match map.get_mut(&key) {
            Some(existing) => {
                if p.progress_count > existing.progress_count
                    || (p.progress_count == existing.progress_count
                        && p.completed_at_millis > existing.completed_at_millis)
                {
                    existing.progress_count = p.progress_count;
                    existing.completed_at_millis = p.completed_at_millis;
                }
            }
            None => {
                let mut inserted = p.clone();
                inserted.id = next_id;
                next_id += 1;
                inserted.habit_id = mapped_habit_id;
                map.insert(key, inserted);
            }
        }
    }
    let mut out: Vec<HabitLog> = map.into_values().collect();
    out.sort_by(|a, b| {
        b.epoch_day
            .cmp(&a.epoch_day)
            .then_with(|| a.habit_id.cmp(&b.habit_id))
    });
    out
}

fn merge_smart_filters(local: &[SmartFilter], peer: &[SmartFilter]) -> Vec<SmartFilter> {
    let mut map: HashMap<String, SmartFilter> = HashMap::new();
    let mut next_id: i64 = local.iter().map(|s| s.id).max().unwrap_or(0) + 1;

    for sf in local {
        map.insert(sf_key(sf), sf.clone());
    }
    for p in peer {
        let key = sf_key(p);
        match map.get_mut(&key) {
            Some(existing) => {
                if existing.deleted_at_millis.is_none() && p.deleted_at_millis.is_some() {
                    existing.deleted_at_millis = p.deleted_at_millis;
                }
            }
            None => {
                let mut inserted = p.clone();
                inserted.id = next_id;
                next_id += 1;
                inserted.sync_id = key.clone();
                map.insert(key, inserted);
            }
        }
    }
    let mut out: Vec<SmartFilter> = map.into_values().collect();
    out.sort_by_key(|s| s.id);
    out
}

/// Executes a device-scoped Syncthing sync:
/// 1. Reads any peer `tazk-*.json` files (excluding `tazk-linux.json`) and merges via LWW.
/// 2. Writes ONLY `tazk-linux.json` atomically so Syncthing never produces `.sync-conflict` files.
pub fn sync_with_folder(
    dir: &Path,
    local: &BackupSnapshot,
) -> Result<(BackupSnapshot, usize), String> {
    if !dir.exists() {
        return Err("Syncthing folder does not exist".to_string());
    }
    let mut merged = local.clone();
    let mut peers_merged = 0usize;

    let entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.starts_with("tazk-") || !name.ends_with(".json") || name == LINUX_SYNC_FILE {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(peer_snap) = backup::from_json(&raw) {
                merged = merge_snapshots(&merged, &peer_snap);
                peers_merged += 1;
            }
        }
    }

    let out_path = dir.join(LINUX_SYNC_FILE);
    let tmp_path = dir.join("tazk-linux.json.tmp");
    let json = backup::to_json(&merged).map_err(|e| e.to_string())?;
    fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, &out_path).map_err(|e| e.to_string())?;

    Ok((merged, peers_merged))
}

/// Computes a lightweight signature over peer `tazk-*.json` files (excluding
/// `tazk-linux.json`) so background polling can detect Syncthing updates without
/// reading or parsing unchanged files.
pub fn folder_peer_signature(dir: &Path) -> Option<u64> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let entries = fs::read_dir(dir).ok()?;
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.starts_with("tazk-") || !name.ends_with(".json") || name == LINUX_SYNC_FILE {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        items.push((name.to_string(), meta.len(), modified));
    }
    items.sort();
    let mut hasher = DefaultHasher::new();
    items.hash(&mut hasher);
    Some(hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        FocusMode, HabitFrequencyType, HabitSection, TaskPriority, TaskRecurrenceRule,
    };

    fn task(id: i64, sync_id: &str, title: &str, updated: i64) -> Task {
        Task {
            id,
            title: title.into(),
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
            created_at_millis: 100,
            sort_order: 0,
            sync_id: sync_id.into(),
            updated_at_millis: updated,
            deleted_at_millis: None,
        }
    }

    fn habit(id: i64, sync_id: &str, name: &str, updated: i64) -> Habit {
        Habit {
            id,
            name: name.into(),
            frequency_type: HabitFrequencyType::Daily,
            days_mask: 127,
            target_per_week: 7,
            reminder_hour: None,
            reminder_minute: None,
            created_at_millis: 100,
            section: HabitSection::Morning,
            start_epoch_day: None,
            goal_days: None,
            daily_target_count: 8,
            unit_label: "cups".into(),
            sync_id: sync_id.into(),
            updated_at_millis: updated,
            deleted_at_millis: None,
        }
    }

    #[test]
    fn merges_offline_tasks_using_last_write_wins() {
        let local = BackupSnapshot {
            version: 7,
            exported_at_millis: 1000,
            tasks: vec![
                task(1, "uuid-a", "Old title", 100),
                task(2, "uuid-b", "Linux only", 200),
            ],
            subtasks: vec![],
            notes: vec![],
            focus_sessions: vec![],
            habits: vec![],
            habit_logs: vec![],
            smart_filters: vec![],
        };
        let peer = BackupSnapshot {
            version: 7,
            exported_at_millis: 2000,
            tasks: vec![
                task(1, "uuid-a", "Android newer", 500),
                task(2, "uuid-c", "Android only", 300),
            ],
            subtasks: vec![],
            notes: vec![],
            focus_sessions: vec![],
            habits: vec![],
            habit_logs: vec![],
            smart_filters: vec![],
        };

        let merged = merge_snapshots(&local, &peer);
        assert_eq!(merged.tasks.len(), 3);
        let a = merged.tasks.iter().find(|t| t.sync_id == "uuid-a").unwrap();
        assert_eq!(a.title, "Android newer");
        assert!(merged.tasks.iter().any(|t| t.sync_id == "uuid-b"));
        assert!(merged.tasks.iter().any(|t| t.sync_id == "uuid-c"));
    }

    #[test]
    fn remaps_subtasks_sessions_and_habit_logs_by_sync_id() {
        let local = BackupSnapshot {
            version: 7,
            exported_at_millis: 1000,
            tasks: vec![task(10, "t-shared", "Shared", 100)],
            subtasks: vec![Subtask {
                id: 1,
                task_id: 10,
                title: "Step 1".into(),
                is_completed: false,
                position: 0,
            }],
            notes: vec![],
            focus_sessions: vec![FocusSession {
                id: 1,
                task_id: Some(10),
                mode: FocusMode::Pomodoro,
                planned_seconds: 1500,
                net_focus_seconds: 1500,
                paused_seconds: 0,
                started_at_millis: 1000,
                ended_at_millis: 2500,
                is_completed: true,
            }],
            habits: vec![habit(20, "h-water", "Water", 100)],
            habit_logs: vec![HabitLog {
                id: 1,
                habit_id: 20,
                epoch_day: 20000,
                completed_at_millis: 1000,
                progress_count: 3,
            }],
            smart_filters: vec![],
        };

        let peer = BackupSnapshot {
            version: 7,
            exported_at_millis: 2000,
            tasks: vec![
                task(1, "t-shared", "Shared", 200),
                task(2, "t-android", "Android task", 250),
            ],
            subtasks: vec![
                Subtask {
                    id: 99,
                    task_id: 1,
                    title: "Step 1".into(),
                    is_completed: true,
                    position: 0,
                },
                Subtask {
                    id: 100,
                    task_id: 2,
                    title: "Android step".into(),
                    is_completed: false,
                    position: 0,
                },
            ],
            notes: vec![],
            focus_sessions: vec![
                FocusSession {
                    id: 50,
                    task_id: Some(1),
                    mode: FocusMode::Pomodoro,
                    planned_seconds: 1500,
                    net_focus_seconds: 1500,
                    paused_seconds: 0,
                    started_at_millis: 1000,
                    ended_at_millis: 2500,
                    is_completed: true,
                },
                FocusSession {
                    id: 51,
                    task_id: Some(2),
                    mode: FocusMode::Pomodoro,
                    planned_seconds: 1500,
                    net_focus_seconds: 1500,
                    paused_seconds: 0,
                    started_at_millis: 5000,
                    ended_at_millis: 6500,
                    is_completed: true,
                },
            ],
            habits: vec![habit(1, "h-water", "Water", 200)],
            habit_logs: vec![
                HabitLog {
                    id: 9,
                    habit_id: 1,
                    epoch_day: 20000,
                    completed_at_millis: 2000,
                    progress_count: 6,
                },
                HabitLog {
                    id: 10,
                    habit_id: 1,
                    epoch_day: 20001,
                    completed_at_millis: 3000,
                    progress_count: 2,
                },
            ],
            smart_filters: vec![],
        };

        let merged = merge_snapshots(&local, &peer);
        let android_task_id = merged
            .tasks
            .iter()
            .find(|t| t.sync_id == "t-android")
            .unwrap()
            .id;

        assert_eq!(merged.subtasks.len(), 2);
        assert!(
            merged
                .subtasks
                .iter()
                .find(|s| s.title == "Step 1")
                .unwrap()
                .is_completed
        );
        assert_eq!(
            merged
                .subtasks
                .iter()
                .find(|s| s.title == "Android step")
                .unwrap()
                .task_id,
            android_task_id
        );

        assert_eq!(merged.focus_sessions.len(), 2);
        assert!(merged
            .focus_sessions
            .iter()
            .any(|s| s.started_at_millis == 5000 && s.task_id == Some(android_task_id)));

        assert_eq!(merged.habit_logs.len(), 2);
        let day_20k = merged
            .habit_logs
            .iter()
            .find(|l| l.epoch_day == 20000)
            .unwrap();
        assert_eq!(day_20k.habit_id, 20);
        assert_eq!(day_20k.progress_count, 6);
    }
}
