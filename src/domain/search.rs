use crate::model::{FocusSession, Habit, Note, Subtask, Task};
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct SearchResults {
    pub tasks: Vec<Task>,
    pub notes: Vec<Note>,
    pub habits: Vec<Habit>,
    pub focus_sessions: Vec<(FocusSession, Option<String>)>,
}

pub fn search_all(
    query: &str,
    tasks: &[Task],
    subtasks: &[Subtask],
    notes: &[Note],
    habits: &[Habit],
    sessions: &[FocusSession],
) -> SearchResults {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return SearchResults::default();
    }

    let mut subtasks_by_task: HashMap<i64, Vec<&Subtask>> = HashMap::new();
    for st in subtasks {
        subtasks_by_task.entry(st.task_id).or_default().push(st);
    }

    let task_titles: HashMap<i64, &str> = tasks.iter().map(|t| (t.id, t.title.as_str())).collect();

    let matched_tasks: Vec<Task> = tasks
        .iter()
        .filter(|t| {
            t.title.to_lowercase().contains(&q)
                || t.notes.to_lowercase().contains(&q)
                || t.tags.to_lowercase().contains(&q)
                || subtasks_by_task
                    .get(&t.id)
                    .map(|list| list.iter().any(|st| st.title.to_lowercase().contains(&q)))
                    .unwrap_or(false)
        })
        .cloned()
        .collect();

    let matched_notes = notes
        .iter()
        .filter(|n| {
            n.deleted_at_millis.is_none()
                && (n.title.to_lowercase().contains(&q)
                    || n.content.to_lowercase().contains(&q)
                    || n.tags.to_lowercase().contains(&q))
        })
        .cloned()
        .collect();

    let matched_habits = habits
        .iter()
        .filter(|h| h.name.to_lowercase().contains(&q))
        .cloned()
        .collect();

    let matched_task_ids: std::collections::HashSet<i64> =
        matched_tasks.iter().map(|t| t.id).collect();

    let matched_sessions = sessions
        .iter()
        .filter(|s| {
            s.task_id
                .map(|id| {
                    matched_task_ids.contains(&id)
                        || task_titles
                            .get(&id)
                            .is_some_and(|title| title.to_lowercase().contains(&q))
                })
                .unwrap_or(false)
        })
        .map(|s| {
            let title = s
                .task_id
                .and_then(|id| task_titles.get(&id))
                .map(|t| (*t).to_string());
            (s.clone(), title)
        })
        .collect();

    SearchResults {
        tasks: matched_tasks,
        notes: matched_notes,
        habits: matched_habits,
        focus_sessions: matched_sessions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        FocusMode, HabitFrequencyType, HabitSection, TaskPriority, TaskRecurrenceRule,
    };

    #[test]
    fn searches_tasks_tags_subtasks_notes_habits_and_excludes_trashed_notes() {
        let tasks = vec![Task {
            id: 1,
            title: "Build Linux app".into(),
            notes: "Rust + GPUI".into(),
            tags: "desktop,rust".into(),
            is_alarm: false,
            priority: TaskPriority::High,
            due_date_epoch_day: None,
            due_time_minutes: None,
            duration_minutes: Some(60),
            reminder_offsets_minutes: String::new(),
            estimated_pomodoros: Some(2),
            completed_pomodoros: 0,
            recurrence_rule: TaskRecurrenceRule::None,
            is_completed: false,
            completed_at_millis: None,
            created_at_millis: 0,
            sort_order: 0,
            sync_id: String::new(),
            updated_at_millis: 0,
            deleted_at_millis: None,
        }];
        let subtasks = vec![Subtask {
            id: 10,
            task_id: 1,
            title: "Fix scroll bug".into(),
            is_completed: false,
            position: 0,
        }];
        let notes = vec![
            Note {
                id: 1,
                title: "Arquitetura".into(),
                content: "Sincronização com Syncthing".into(),
                tags: "sync".into(),
                is_pinned: false,
                is_locked: false,
                deleted_at_millis: None,
                created_at_millis: 0,
                updated_at_millis: 0,
                sync_id: String::new(),
            },
            Note {
                id: 2,
                title: "Syncthing antigo".into(),
                content: "lixeira".into(),
                tags: String::new(),
                is_pinned: false,
                is_locked: false,
                deleted_at_millis: Some(999),
                created_at_millis: 0,
                updated_at_millis: 0,
                sync_id: String::new(),
            },
        ];
        let habits = vec![Habit {
            id: 1,
            name: "Leitura rust".into(),
            frequency_type: HabitFrequencyType::Daily,
            days_mask: 127,
            target_per_week: 7,
            reminder_hour: None,
            reminder_minute: None,
            created_at_millis: 0,
            section: HabitSection::Evening,
            start_epoch_day: None,
            goal_days: Some(30),
            daily_target_count: 1,
            unit_label: String::new(),
            sync_id: String::new(),
            updated_at_millis: 0,
            deleted_at_millis: None,
        }];
        let sessions = vec![FocusSession {
            id: 1,
            task_id: Some(1),
            mode: FocusMode::Pomodoro,
            planned_seconds: 1500,
            net_focus_seconds: 1500,
            paused_seconds: 0,
            started_at_millis: 0,
            ended_at_millis: 1_500_000,
            is_completed: true,
        }];

        let r_rust = search_all("rust", &tasks, &subtasks, &notes, &habits, &sessions);
        assert_eq!(r_rust.tasks.len(), 1);
        assert_eq!(r_rust.habits.len(), 1);
        assert_eq!(r_rust.focus_sessions.len(), 1);

        let r_sub = search_all("scroll", &tasks, &subtasks, &notes, &habits, &sessions);
        assert_eq!(r_sub.tasks.len(), 1);

        let r_sync = search_all("syncthing", &tasks, &subtasks, &notes, &habits, &sessions);
        assert_eq!(r_sync.notes.len(), 1);
        assert_eq!(r_sync.notes[0].id, 1);

        let r_empty = search_all("   ", &tasks, &subtasks, &notes, &habits, &sessions);
        assert!(r_empty.tasks.is_empty());
        assert!(r_empty.notes.is_empty());
    }
}
