use crate::model::{
    BackupSnapshot, FocusMode, FocusSession, Habit, HabitFrequencyType, HabitLog, HabitSection,
    Note, SmartFilter, SmartFilterDueWindow, Subtask, Task, TaskPriority, TaskRecurrenceRule,
};
use chrono::Utc;
use directories::ProjectDirs;
use rusqlite::{params, Connection, Result};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn db_path() -> PathBuf {
        if let Some(proj) = ProjectDirs::from("com", "tazk", "tazk") {
            proj.data_local_dir().join("tazk.db")
        } else {
            PathBuf::from("tazk.db")
        }
    }

    pub fn open_default() -> Result<Self> {
        let path = Self::db_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init()?;
        Ok(db)
    }

    fn ensure_column(&self, table: &str, column: &str, definition: &str) -> Result<()> {
        let pragma = format!("PRAGMA table_info({table})");
        let mut stmt = self.conn.prepare(&pragma)?;
        let exists = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .filter_map(|r| r.ok())
            .any(|name| name == column);
        if !exists {
            let sql = format!("ALTER TABLE {table} ADD COLUMN {column} {definition}");
            self.conn.execute(&sql, [])?;
        }
        Ok(())
    }

    fn init(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            PRAGMA foreign_keys = ON;
            CREATE TABLE IF NOT EXISTS tasks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                notes TEXT NOT NULL DEFAULT '',
                priority INTEGER NOT NULL DEFAULT 0,
                due_date_epoch_day INTEGER,
                due_time_minutes INTEGER,
                recurrence_rule TEXT NOT NULL DEFAULT 'NONE',
                is_completed INTEGER NOT NULL DEFAULT 0,
                completed_at_millis INTEGER,
                created_at_millis INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS subtasks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                task_id INTEGER NOT NULL,
                title TEXT NOT NULL,
                is_completed INTEGER NOT NULL DEFAULT 0,
                position INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY(task_id) REFERENCES tasks(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS index_subtasks_task_id ON subtasks(task_id);
            CREATE TABLE IF NOT EXISTS notes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL DEFAULT '',
                content TEXT NOT NULL DEFAULT '',
                tags TEXT NOT NULL DEFAULT '',
                is_pinned INTEGER NOT NULL DEFAULT 0,
                is_locked INTEGER NOT NULL DEFAULT 0,
                deleted_at_millis INTEGER,
                created_at_millis INTEGER NOT NULL,
                updated_at_millis INTEGER NOT NULL,
                sync_id TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS smart_filters (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                priority_level INTEGER,
                tag_filter TEXT NOT NULL DEFAULT '',
                due_window TEXT NOT NULL DEFAULT 'ANY',
                created_at_millis INTEGER NOT NULL,
                sync_id TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS focus_sessions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                task_id INTEGER,
                mode TEXT NOT NULL,
                planned_seconds INTEGER NOT NULL,
                net_focus_seconds INTEGER NOT NULL,
                paused_seconds INTEGER NOT NULL,
                started_at_millis INTEGER NOT NULL,
                ended_at_millis INTEGER NOT NULL,
                is_completed INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS habits (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                frequency_type TEXT NOT NULL,
                days_mask INTEGER NOT NULL DEFAULT 127,
                target_per_week INTEGER NOT NULL DEFAULT 7,
                reminder_hour INTEGER,
                reminder_minute INTEGER,
                created_at_millis INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS habit_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                habit_id INTEGER NOT NULL,
                epoch_day INTEGER NOT NULL,
                completed_at_millis INTEGER NOT NULL,
                FOREIGN KEY(habit_id) REFERENCES habits(id) ON DELETE CASCADE
            );
            CREATE UNIQUE INDEX IF NOT EXISTS index_habit_logs_habit_day
                ON habit_logs(habit_id, epoch_day);
            ",
        )?;

        // Idempotent v7 Android parity + Syncthing groundwork migrations
        self.ensure_column("tasks", "tags", "TEXT NOT NULL DEFAULT ''")?;
        self.ensure_column("tasks", "is_alarm", "INTEGER NOT NULL DEFAULT 0")?;
        self.ensure_column("tasks", "duration_minutes", "INTEGER")?;
        self.ensure_column(
            "tasks",
            "reminder_offsets_minutes",
            "TEXT NOT NULL DEFAULT ''",
        )?;
        self.ensure_column("tasks", "estimated_pomodoros", "INTEGER")?;
        self.ensure_column("tasks", "completed_pomodoros", "INTEGER NOT NULL DEFAULT 0")?;
        self.ensure_column("tasks", "sort_order", "INTEGER NOT NULL DEFAULT 0")?;
        self.ensure_column("tasks", "sync_id", "TEXT NOT NULL DEFAULT ''")?;
        self.ensure_column("tasks", "updated_at_millis", "INTEGER NOT NULL DEFAULT 0")?;
        self.ensure_column("tasks", "deleted_at_millis", "INTEGER")?;

        self.ensure_column("habits", "section", "TEXT NOT NULL DEFAULT 'ANYTIME'")?;
        self.ensure_column("habits", "start_epoch_day", "INTEGER")?;
        self.ensure_column("habits", "goal_days", "INTEGER")?;
        self.ensure_column("habits", "daily_target_count", "INTEGER NOT NULL DEFAULT 1")?;
        self.ensure_column("habits", "unit_label", "TEXT NOT NULL DEFAULT ''")?;
        self.ensure_column("habits", "sync_id", "TEXT NOT NULL DEFAULT ''")?;
        self.ensure_column("habits", "updated_at_millis", "INTEGER NOT NULL DEFAULT 0")?;
        self.ensure_column("habits", "deleted_at_millis", "INTEGER")?;

        self.ensure_column("smart_filters", "deleted_at_millis", "INTEGER")?;

        self.ensure_column("habit_logs", "progress_count", "INTEGER NOT NULL DEFAULT 1")?;

        Ok(())
    }

    // ---- Tasks & Subtasks ----

    pub fn get_all_tasks(&self) -> Result<Vec<Task>> {
        self.query_tasks(false)
    }

    fn query_tasks(&self, include_deleted: bool) -> Result<Vec<Task>> {
        let where_clause = if include_deleted {
            ""
        } else {
            "WHERE deleted_at_millis IS NULL"
        };
        let sql = format!(
            "SELECT id, title, notes, tags, is_alarm, priority, due_date_epoch_day,
                    due_time_minutes, duration_minutes, reminder_offsets_minutes,
                    estimated_pomodoros, completed_pomodoros, recurrence_rule,
                    is_completed, completed_at_millis, created_at_millis,
                    sort_order, sync_id, updated_at_millis, deleted_at_millis
             FROM tasks
             {where_clause}
             ORDER BY is_completed ASC, sort_order ASC, due_date_epoch_day ASC, priority DESC, created_at_millis DESC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], |row| {
            Ok(Task {
                id: row.get(0)?,
                title: row.get(1)?,
                notes: row.get(2)?,
                tags: row.get(3)?,
                is_alarm: row.get::<_, i32>(4)? != 0,
                priority: TaskPriority::from_level(row.get(5)?),
                due_date_epoch_day: row.get(6)?,
                due_time_minutes: row.get(7)?,
                duration_minutes: row.get(8)?,
                reminder_offsets_minutes: row.get(9)?,
                estimated_pomodoros: row.get(10)?,
                completed_pomodoros: row.get(11)?,
                recurrence_rule: TaskRecurrenceRule::from_str_lossy(&row.get::<_, String>(12)?),
                is_completed: row.get::<_, i32>(13)? != 0,
                completed_at_millis: row.get(14)?,
                created_at_millis: row.get(15)?,
                sort_order: row.get(16)?,
                sync_id: row.get(17)?,
                updated_at_millis: row.get(18)?,
                deleted_at_millis: row.get(19)?,
            })
        })?;
        rows.collect()
    }

    pub fn save_task(&self, task: &Task) -> Result<i64> {
        let now = Utc::now().timestamp_millis();
        let sync_id = if task.sync_id.is_empty() {
            gen_sync_id("task", now)
        } else {
            task.sync_id.clone()
        };
        let updated = if task.updated_at_millis > 0 {
            task.updated_at_millis
        } else {
            now
        };

        if task.id > 0 {
            self.conn.execute(
                "UPDATE tasks SET
                    title = ?1, notes = ?2, tags = ?3, is_alarm = ?4, priority = ?5,
                    due_date_epoch_day = ?6, due_time_minutes = ?7, duration_minutes = ?8,
                    reminder_offsets_minutes = ?9, estimated_pomodoros = ?10,
                    completed_pomodoros = ?11, recurrence_rule = ?12, is_completed = ?13,
                    completed_at_millis = ?14, sort_order = ?15, sync_id = ?16,
                    updated_at_millis = ?17, deleted_at_millis = ?18
                 WHERE id = ?19",
                params![
                    task.title,
                    task.notes,
                    task.tags,
                    if task.is_alarm { 1 } else { 0 },
                    task.priority.level(),
                    task.due_date_epoch_day,
                    task.due_time_minutes,
                    task.duration_minutes,
                    task.reminder_offsets_minutes,
                    task.estimated_pomodoros,
                    task.completed_pomodoros,
                    task.recurrence_rule.as_str(),
                    if task.is_completed { 1 } else { 0 },
                    task.completed_at_millis,
                    task.sort_order,
                    sync_id,
                    updated,
                    task.deleted_at_millis,
                    task.id,
                ],
            )?;
            Ok(task.id)
        } else {
            self.conn.execute(
                "INSERT INTO tasks (
                    title, notes, tags, is_alarm, priority, due_date_epoch_day,
                    due_time_minutes, duration_minutes, reminder_offsets_minutes,
                    estimated_pomodoros, completed_pomodoros, recurrence_rule,
                    is_completed, completed_at_millis, created_at_millis,
                    sort_order, sync_id, updated_at_millis, deleted_at_millis
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
                params![
                    task.title,
                    task.notes,
                    task.tags,
                    if task.is_alarm { 1 } else { 0 },
                    task.priority.level(),
                    task.due_date_epoch_day,
                    task.due_time_minutes,
                    task.duration_minutes,
                    task.reminder_offsets_minutes,
                    task.estimated_pomodoros,
                    task.completed_pomodoros,
                    task.recurrence_rule.as_str(),
                    if task.is_completed { 1 } else { 0 },
                    task.completed_at_millis,
                    if task.created_at_millis > 0 { task.created_at_millis } else { now },
                    task.sort_order,
                    sync_id,
                    updated,
                    task.deleted_at_millis,
                ],
            )?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    pub fn update_task_sort_orders(&mut self, ordered_ids: &[i64]) -> Result<()> {
        let tx = self.conn.transaction()?;
        let now = Utc::now().timestamp_millis();
        for (idx, id) in ordered_ids.iter().enumerate() {
            tx.execute(
                "UPDATE tasks SET sort_order = ?1, updated_at_millis = ?2 WHERE id = ?3",
                params![idx as i32, now, id],
            )?;
        }
        tx.commit()
    }

    pub fn increment_task_pomodoro(&self, task_id: i64) -> Result<()> {
        let now = Utc::now().timestamp_millis();
        self.conn.execute(
            "UPDATE tasks SET completed_pomodoros = completed_pomodoros + 1, updated_at_millis = ?1 WHERE id = ?2",
            params![now, task_id],
        )?;
        Ok(())
    }

    #[allow(dead_code)]
    pub fn delete_task(&self, task_id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM tasks WHERE id = ?1", params![task_id])?;
        Ok(())
    }

    pub fn soft_delete_task(&self, task_id: i64) -> Result<()> {
        let now = Utc::now().timestamp_millis();
        self.conn.execute(
            "UPDATE tasks SET deleted_at_millis = ?1, updated_at_millis = ?1 WHERE id = ?2",
            params![now, task_id],
        )?;
        Ok(())
    }

    pub fn restore_task(&self, task_id: i64) -> Result<()> {
        let now = Utc::now().timestamp_millis();
        self.conn.execute(
            "UPDATE tasks SET deleted_at_millis = NULL, updated_at_millis = ?1 WHERE id = ?2",
            params![now, task_id],
        )?;
        Ok(())
    }

    pub fn postpone_overdue_to_today(&self, today_epoch_day: i64) -> Result<()> {
        let now = Utc::now().timestamp_millis();
        self.conn.execute(
            "UPDATE tasks SET due_date_epoch_day = ?1, updated_at_millis = ?2
             WHERE is_completed = 0 AND deleted_at_millis IS NULL
               AND due_date_epoch_day IS NOT NULL AND due_date_epoch_day < ?1",
            params![today_epoch_day, now],
        )?;
        Ok(())
    }

    pub fn get_all_subtasks(&self) -> Result<Vec<Subtask>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, task_id, title, is_completed, position
             FROM subtasks
             ORDER BY task_id ASC, position ASC, id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Subtask {
                id: row.get(0)?,
                task_id: row.get(1)?,
                title: row.get(2)?,
                is_completed: row.get::<_, i32>(3)? != 0,
                position: row.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn replace_subtasks_for_task(&mut self, task_id: i64, items: &[Subtask]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM subtasks WHERE task_id = ?1", params![task_id])?;
        for (idx, item) in items.iter().enumerate() {
            let trimmed = item.title.trim();
            if trimmed.is_empty() {
                continue;
            }
            tx.execute(
                "INSERT INTO subtasks (task_id, title, is_completed, position)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    task_id,
                    trimmed,
                    if item.is_completed { 1 } else { 0 },
                    idx as i32
                ],
            )?;
        }
        tx.commit()
    }

    pub fn set_subtask_completed(&self, subtask_id: i64, completed: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE subtasks SET is_completed = ?1 WHERE id = ?2",
            params![if completed { 1 } else { 0 }, subtask_id],
        )?;
        Ok(())
    }

    // ---- Notes ----

    pub fn get_all_notes(&self) -> Result<Vec<Note>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, content, tags, is_pinned, is_locked, deleted_at_millis,
                    created_at_millis, updated_at_millis, sync_id
             FROM notes
             ORDER BY is_pinned DESC, updated_at_millis DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Note {
                id: row.get(0)?,
                title: row.get(1)?,
                content: row.get(2)?,
                tags: row.get(3)?,
                is_pinned: row.get::<_, i32>(4)? != 0,
                is_locked: row.get::<_, i32>(5)? != 0,
                deleted_at_millis: row.get(6)?,
                created_at_millis: row.get(7)?,
                updated_at_millis: row.get(8)?,
                sync_id: row.get(9)?,
            })
        })?;
        rows.collect()
    }

    pub fn save_note(&self, note: &Note) -> Result<i64> {
        let now = Utc::now().timestamp_millis();
        let sync_id = if note.sync_id.is_empty() {
            gen_sync_id("note", now)
        } else {
            note.sync_id.clone()
        };
        if note.id > 0 {
            self.conn.execute(
                "UPDATE notes SET
                    title = ?1, content = ?2, tags = ?3, is_pinned = ?4, is_locked = ?5,
                    deleted_at_millis = ?6, updated_at_millis = ?7, sync_id = ?8
                 WHERE id = ?9",
                params![
                    note.title,
                    note.content,
                    note.tags,
                    if note.is_pinned { 1 } else { 0 },
                    if note.is_locked { 1 } else { 0 },
                    note.deleted_at_millis,
                    if note.updated_at_millis > 0 {
                        note.updated_at_millis
                    } else {
                        now
                    },
                    sync_id,
                    note.id,
                ],
            )?;
            Ok(note.id)
        } else {
            self.conn.execute(
                "INSERT INTO notes (
                    title, content, tags, is_pinned, is_locked, deleted_at_millis,
                    created_at_millis, updated_at_millis, sync_id
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    note.title,
                    note.content,
                    note.tags,
                    if note.is_pinned { 1 } else { 0 },
                    if note.is_locked { 1 } else { 0 },
                    note.deleted_at_millis,
                    if note.created_at_millis > 0 {
                        note.created_at_millis
                    } else {
                        now
                    },
                    if note.updated_at_millis > 0 {
                        note.updated_at_millis
                    } else {
                        now
                    },
                    sync_id,
                ],
            )?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    pub fn delete_note_permanently(&self, note_id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM notes WHERE id = ?1", params![note_id])?;
        Ok(())
    }

    // ---- Smart Filters ----

    pub fn get_all_smart_filters(&self) -> Result<Vec<SmartFilter>> {
        self.query_smart_filters(false)
    }

    fn query_smart_filters(&self, include_deleted: bool) -> Result<Vec<SmartFilter>> {
        let where_clause = if include_deleted {
            ""
        } else {
            "WHERE deleted_at_millis IS NULL"
        };
        let sql = format!(
            "SELECT id, name, priority_level, tag_filter, due_window, created_at_millis, sync_id, deleted_at_millis
             FROM smart_filters
             {where_clause}
             ORDER BY id ASC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], |row| {
            Ok(SmartFilter {
                id: row.get(0)?,
                name: row.get(1)?,
                priority_level: row.get(2)?,
                tag_filter: row.get(3)?,
                due_window: SmartFilterDueWindow::from_str_lossy(&row.get::<_, String>(4)?),
                created_at_millis: row.get(5)?,
                sync_id: row.get(6)?,
                deleted_at_millis: row.get(7)?,
            })
        })?;
        rows.collect()
    }

    pub fn save_smart_filter(&self, filter: &SmartFilter) -> Result<i64> {
        let now = Utc::now().timestamp_millis();
        let sync_id = if filter.sync_id.is_empty() {
            gen_sync_id("sf", now)
        } else {
            filter.sync_id.clone()
        };
        if filter.id > 0 {
            self.conn.execute(
                "UPDATE smart_filters SET
                    name = ?1, priority_level = ?2, tag_filter = ?3, due_window = ?4, sync_id = ?5, deleted_at_millis = ?6
                 WHERE id = ?7",
                params![
                    filter.name,
                    filter.priority_level,
                    filter.tag_filter,
                    filter.due_window.as_str(),
                    sync_id,
                    filter.deleted_at_millis,
                    filter.id,
                ],
            )?;
            Ok(filter.id)
        } else {
            self.conn.execute(
                "INSERT INTO smart_filters (name, priority_level, tag_filter, due_window, created_at_millis, sync_id, deleted_at_millis)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    filter.name,
                    filter.priority_level,
                    filter.tag_filter,
                    filter.due_window.as_str(),
                    if filter.created_at_millis > 0 { filter.created_at_millis } else { now },
                    sync_id,
                    filter.deleted_at_millis,
                ],
            )?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    #[allow(dead_code)]
    pub fn delete_smart_filter(&self, filter_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM smart_filters WHERE id = ?1",
            params![filter_id],
        )?;
        Ok(())
    }

    pub fn soft_delete_smart_filter(&self, filter_id: i64) -> Result<()> {
        let now = Utc::now().timestamp_millis();
        self.conn.execute(
            "UPDATE smart_filters SET deleted_at_millis = ?1 WHERE id = ?2",
            params![now, filter_id],
        )?;
        Ok(())
    }

    // ---- Focus Sessions ----

    pub fn get_all_focus_sessions(&self) -> Result<Vec<FocusSession>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, task_id, mode, planned_seconds, net_focus_seconds, paused_seconds,
                    started_at_millis, ended_at_millis, is_completed
             FROM focus_sessions
             ORDER BY ended_at_millis DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(FocusSession {
                id: row.get(0)?,
                task_id: row.get(1)?,
                mode: FocusMode::from_str_lossy(&row.get::<_, String>(2)?),
                planned_seconds: row.get(3)?,
                net_focus_seconds: row.get(4)?,
                paused_seconds: row.get(5)?,
                started_at_millis: row.get(6)?,
                ended_at_millis: row.get(7)?,
                is_completed: row.get::<_, i32>(8)? != 0,
            })
        })?;
        rows.collect()
    }

    pub fn save_focus_session(&self, session: &FocusSession) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO focus_sessions (
                task_id, mode, planned_seconds, net_focus_seconds, paused_seconds,
                started_at_millis, ended_at_millis, is_completed
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                session.task_id,
                session.mode.as_str(),
                session.planned_seconds,
                session.net_focus_seconds,
                session.paused_seconds,
                session.started_at_millis,
                session.ended_at_millis,
                if session.is_completed { 1 } else { 0 },
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    // ---- Habits & Logs ----

    pub fn get_all_habits(&self) -> Result<Vec<Habit>> {
        self.query_habits(false)
    }

    fn query_habits(&self, include_deleted: bool) -> Result<Vec<Habit>> {
        let where_clause = if include_deleted {
            ""
        } else {
            "WHERE deleted_at_millis IS NULL"
        };
        let sql = format!(
            "SELECT id, name, frequency_type, days_mask, target_per_week, reminder_hour,
                    reminder_minute, created_at_millis, section, start_epoch_day,
                    goal_days, daily_target_count, unit_label, sync_id, updated_at_millis,
                    deleted_at_millis
             FROM habits
             {where_clause}
             ORDER BY created_at_millis ASC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], |row| {
            Ok(Habit {
                id: row.get(0)?,
                name: row.get(1)?,
                frequency_type: HabitFrequencyType::from_str_lossy(&row.get::<_, String>(2)?),
                days_mask: row.get(3)?,
                target_per_week: row.get(4)?,
                reminder_hour: row.get(5)?,
                reminder_minute: row.get(6)?,
                created_at_millis: row.get(7)?,
                section: HabitSection::from_str_lossy(&row.get::<_, String>(8)?),
                start_epoch_day: row.get(9)?,
                goal_days: row.get(10)?,
                daily_target_count: row.get(11)?,
                unit_label: row.get(12)?,
                sync_id: row.get(13)?,
                updated_at_millis: row.get(14)?,
                deleted_at_millis: row.get(15)?,
            })
        })?;
        rows.collect()
    }

    pub fn save_habit(&self, habit: &Habit) -> Result<i64> {
        let now = Utc::now().timestamp_millis();
        let sync_id = if habit.sync_id.is_empty() {
            gen_sync_id("habit", now)
        } else {
            habit.sync_id.clone()
        };
        let updated = if habit.updated_at_millis > 0 {
            habit.updated_at_millis
        } else {
            now
        };
        if habit.id > 0 {
            self.conn.execute(
                "UPDATE habits SET
                    name = ?1, frequency_type = ?2, days_mask = ?3, target_per_week = ?4,
                    reminder_hour = ?5, reminder_minute = ?6, section = ?7,
                    start_epoch_day = ?8, goal_days = ?9, daily_target_count = ?10,
                    unit_label = ?11, sync_id = ?12, updated_at_millis = ?13, deleted_at_millis = ?14
                 WHERE id = ?15",
                params![
                    habit.name,
                    habit.frequency_type.as_str(),
                    habit.days_mask,
                    habit.target_per_week,
                    habit.reminder_hour,
                    habit.reminder_minute,
                    habit.section.as_str(),
                    habit.start_epoch_day,
                    habit.goal_days,
                    habit.daily_target_count.max(1),
                    habit.unit_label,
                    sync_id,
                    updated,
                    habit.deleted_at_millis,
                    habit.id,
                ],
            )?;
            Ok(habit.id)
        } else {
            self.conn.execute(
                "INSERT INTO habits (
                    name, frequency_type, days_mask, target_per_week, reminder_hour,
                    reminder_minute, created_at_millis, section, start_epoch_day,
                    goal_days, daily_target_count, unit_label, sync_id, updated_at_millis, deleted_at_millis
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    habit.name,
                    habit.frequency_type.as_str(),
                    habit.days_mask,
                    habit.target_per_week,
                    habit.reminder_hour,
                    habit.reminder_minute,
                    if habit.created_at_millis > 0 { habit.created_at_millis } else { now },
                    habit.section.as_str(),
                    habit.start_epoch_day,
                    habit.goal_days,
                    habit.daily_target_count.max(1),
                    habit.unit_label,
                    sync_id,
                    updated,
                    habit.deleted_at_millis,
                ],
            )?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    #[allow(dead_code)]
    pub fn delete_habit(&self, habit_id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM habits WHERE id = ?1", params![habit_id])?;
        Ok(())
    }

    pub fn soft_delete_habit(&self, habit_id: i64) -> Result<()> {
        let now = Utc::now().timestamp_millis();
        self.conn.execute(
            "UPDATE habits SET deleted_at_millis = ?1, updated_at_millis = ?1 WHERE id = ?2",
            params![now, habit_id],
        )?;
        Ok(())
    }

    pub fn restore_habit(&self, habit_id: i64) -> Result<()> {
        let now = Utc::now().timestamp_millis();
        self.conn.execute(
            "UPDATE habits SET deleted_at_millis = NULL, updated_at_millis = ?1 WHERE id = ?2",
            params![now, habit_id],
        )?;
        Ok(())
    }

    pub fn get_all_habit_logs(&self) -> Result<Vec<HabitLog>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, habit_id, epoch_day, completed_at_millis, progress_count
             FROM habit_logs
             ORDER BY epoch_day DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(HabitLog {
                id: row.get(0)?,
                habit_id: row.get(1)?,
                epoch_day: row.get(2)?,
                completed_at_millis: row.get(3)?,
                progress_count: row.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn set_habit_completed(
        &self,
        habit_id: i64,
        epoch_day: i64,
        completed: bool,
    ) -> Result<()> {
        if completed {
            let now = Utc::now().timestamp_millis();
            self.conn.execute(
                "INSERT INTO habit_logs (habit_id, epoch_day, completed_at_millis, progress_count)
                 VALUES (?1, ?2, ?3, 1)
                 ON CONFLICT(habit_id, epoch_day) DO UPDATE SET completed_at_millis = ?3",
                params![habit_id, epoch_day, now],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM habit_logs WHERE habit_id = ?1 AND epoch_day = ?2",
                params![habit_id, epoch_day],
            )?;
        }
        Ok(())
    }

    pub fn set_habit_progress(&self, habit_id: i64, epoch_day: i64, count: i32) -> Result<()> {
        if count <= 0 {
            self.conn.execute(
                "DELETE FROM habit_logs WHERE habit_id = ?1 AND epoch_day = ?2",
                params![habit_id, epoch_day],
            )?;
        } else {
            let now = Utc::now().timestamp_millis();
            self.conn.execute(
                "INSERT INTO habit_logs (habit_id, epoch_day, completed_at_millis, progress_count)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(habit_id, epoch_day) DO UPDATE SET progress_count = ?4, completed_at_millis = ?3",
                params![habit_id, epoch_day, now, count],
            )?;
        }
        Ok(())
    }

    // ---- Backup Snapshot ----

    pub fn export_snapshot(&self) -> Result<BackupSnapshot> {
        Ok(BackupSnapshot {
            version: 7,
            exported_at_millis: Utc::now().timestamp_millis(),
            tasks: self.query_tasks(true)?,
            subtasks: self.get_all_subtasks()?,
            notes: self.get_all_notes()?,
            focus_sessions: self.get_all_focus_sessions()?,
            habits: self.query_habits(true)?,
            habit_logs: self.get_all_habit_logs()?,
            smart_filters: self.query_smart_filters(true)?,
        })
    }

    pub fn import_snapshot(&mut self, snapshot: &BackupSnapshot) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute_batch(
            "
            DELETE FROM habit_logs;
            DELETE FROM habits;
            DELETE FROM focus_sessions;
            DELETE FROM subtasks;
            DELETE FROM tasks;
            DELETE FROM notes;
            DELETE FROM smart_filters;
            ",
        )?;

        for t in &snapshot.tasks {
            tx.execute(
                "INSERT INTO tasks (
                    id, title, notes, tags, is_alarm, priority, due_date_epoch_day,
                    due_time_minutes, duration_minutes, reminder_offsets_minutes,
                    estimated_pomodoros, completed_pomodoros, recurrence_rule,
                    is_completed, completed_at_millis, created_at_millis,
                    sort_order, sync_id, updated_at_millis, deleted_at_millis
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
                params![
                    t.id,
                    t.title,
                    t.notes,
                    t.tags,
                    if t.is_alarm { 1 } else { 0 },
                    t.priority.level(),
                    t.due_date_epoch_day,
                    t.due_time_minutes,
                    t.duration_minutes,
                    t.reminder_offsets_minutes,
                    t.estimated_pomodoros,
                    t.completed_pomodoros,
                    t.recurrence_rule.as_str(),
                    if t.is_completed { 1 } else { 0 },
                    t.completed_at_millis,
                    t.created_at_millis,
                    t.sort_order,
                    t.sync_id,
                    t.updated_at_millis,
                    t.deleted_at_millis,
                ],
            )?;
        }

        for st in &snapshot.subtasks {
            tx.execute(
                "INSERT INTO subtasks (id, task_id, title, is_completed, position)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    st.id,
                    st.task_id,
                    st.title,
                    if st.is_completed { 1 } else { 0 },
                    st.position,
                ],
            )?;
        }

        for n in &snapshot.notes {
            tx.execute(
                "INSERT INTO notes (
                    id, title, content, tags, is_pinned, is_locked, deleted_at_millis,
                    created_at_millis, updated_at_millis, sync_id
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    n.id,
                    n.title,
                    n.content,
                    n.tags,
                    if n.is_pinned { 1 } else { 0 },
                    if n.is_locked { 1 } else { 0 },
                    n.deleted_at_millis,
                    n.created_at_millis,
                    n.updated_at_millis,
                    n.sync_id,
                ],
            )?;
        }

        for s in &snapshot.focus_sessions {
            tx.execute(
                "INSERT INTO focus_sessions (
                    id, task_id, mode, planned_seconds, net_focus_seconds, paused_seconds,
                    started_at_millis, ended_at_millis, is_completed
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    s.id,
                    s.task_id,
                    s.mode.as_str(),
                    s.planned_seconds,
                    s.net_focus_seconds,
                    s.paused_seconds,
                    s.started_at_millis,
                    s.ended_at_millis,
                    if s.is_completed { 1 } else { 0 },
                ],
            )?;
        }

        for h in &snapshot.habits {
            tx.execute(
                "INSERT INTO habits (
                    id, name, frequency_type, days_mask, target_per_week, reminder_hour,
                    reminder_minute, created_at_millis, section, start_epoch_day,
                    goal_days, daily_target_count, unit_label, sync_id, updated_at_millis, deleted_at_millis
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    h.id,
                    h.name,
                    h.frequency_type.as_str(),
                    h.days_mask,
                    h.target_per_week,
                    h.reminder_hour,
                    h.reminder_minute,
                    h.created_at_millis,
                    h.section.as_str(),
                    h.start_epoch_day,
                    h.goal_days,
                    h.daily_target_count.max(1),
                    h.unit_label,
                    h.sync_id,
                    h.updated_at_millis,
                    h.deleted_at_millis,
                ],
            )?;
        }

        for l in &snapshot.habit_logs {
            tx.execute(
                "INSERT INTO habit_logs (id, habit_id, epoch_day, completed_at_millis, progress_count)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    l.id,
                    l.habit_id,
                    l.epoch_day,
                    l.completed_at_millis,
                    l.progress_count.max(1),
                ],
            )?;
        }

        for sf in &snapshot.smart_filters {
            tx.execute(
                "INSERT INTO smart_filters (id, name, priority_level, tag_filter, due_window, created_at_millis, sync_id, deleted_at_millis)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    sf.id,
                    sf.name,
                    sf.priority_level,
                    sf.tag_filter,
                    sf.due_window.as_str(),
                    sf.created_at_millis,
                    sf.sync_id,
                    sf.deleted_at_millis,
                ],
            )?;
        }

        tx.commit()
    }
}

static SYNC_ID_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn gen_sync_id(prefix: &str, now_millis: i64) -> String {
    let sequence = SYNC_ID_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{now_millis}-{}-{sequence}", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::backup;

    #[test]
    fn migrates_and_roundtrips_android_v7_snapshot() {
        let db = Database::open_in_memory().expect("in-memory db");
        let task_id = db
            .save_task(&Task {
                id: 0,
                title: "Estudar Rust".into(),
                notes: "Cap 4".into(),
                tags: "dev,rust".into(),
                is_alarm: false,
                priority: TaskPriority::High,
                due_date_epoch_day: Some(20000),
                due_time_minutes: Some(540),
                duration_minutes: Some(60),
                reminder_offsets_minutes: "15,5".into(),
                estimated_pomodoros: Some(2),
                completed_pomodoros: 1,
                recurrence_rule: TaskRecurrenceRule::None,
                is_completed: false,
                completed_at_millis: None,
                created_at_millis: 1000,
                sort_order: 3,
                sync_id: String::new(),
                updated_at_millis: 0,
                deleted_at_millis: None,
            })
            .expect("save task");

        db.save_note(&Note {
            id: 0,
            title: "Ideias".into(),
            content: "- [ ] Item 1\n- [x] Item 2".into(),
            tags: "prod".into(),
            is_pinned: true,
            is_locked: false,
            deleted_at_millis: None,
            created_at_millis: 1000,
            updated_at_millis: 2000,
            sync_id: String::new(),
        })
        .expect("save note");

        db.save_smart_filter(&SmartFilter {
            id: 0,
            name: "Urgentes".into(),
            priority_level: Some(3),
            tag_filter: "dev".into(),
            due_window: SmartFilterDueWindow::Any,
            created_at_millis: 1000,
            sync_id: String::new(),
            deleted_at_millis: None,
        })
        .expect("save smart filter");

        let snap = db.export_snapshot().expect("export");
        assert_eq!(snap.version, 7);
        assert_eq!(snap.tasks.len(), 1);
        assert_eq!(snap.tasks[0].id, task_id);
        assert_eq!(snap.notes.len(), 1);
        assert_eq!(snap.smart_filters.len(), 1);

        let json = backup::to_json(&snap).expect("serialize");
        let parsed = backup::from_json(&json).expect("deserialize");
        let mut db2 = Database::open_in_memory().expect("in-memory db 2");
        db2.import_snapshot(&parsed).expect("import");
        assert_eq!(db2.get_all_tasks().unwrap().len(), 1);
        assert_eq!(db2.get_all_notes().unwrap().len(), 1);
        assert_eq!(db2.get_all_smart_filters().unwrap().len(), 1);
    }

    #[test]
    fn parses_legacy_android_json_v2() {
        let raw = r#"{
            "version": 2,
            "exportedAtMillis": 1700000000,
            "tasks": [
                {
                    "id": 1,
                    "title": "Old task",
                    "priority": 2,
                    "dueDateEpochDay": null,
                    "dueTimeMinutes": null,
                    "createdAtMillis": 1700000000
                }
            ]
        }"#;
        let snap = backup::from_json(raw).expect("parse legacy json");
        assert_eq!(snap.tasks.len(), 1);
        assert_eq!(snap.tasks[0].title, "Old task");
        assert!(snap.notes.is_empty());
        assert!(snap.smart_filters.is_empty());
    }

    #[test]
    fn reorders_tasks_and_increments_pomodoros_persistently() {
        let mut db = Database::open_in_memory().expect("in-memory db");
        let t1 = db
            .save_task(&Task {
                id: 0,
                title: "First".into(),
                notes: String::new(),
                tags: String::new(),
                is_alarm: false,
                priority: TaskPriority::None,
                due_date_epoch_day: None,
                due_time_minutes: None,
                duration_minutes: None,
                reminder_offsets_minutes: String::new(),
                estimated_pomodoros: Some(3),
                completed_pomodoros: 0,
                recurrence_rule: TaskRecurrenceRule::None,
                is_completed: false,
                completed_at_millis: None,
                created_at_millis: 100,
                sort_order: 0,
                sync_id: String::new(),
                updated_at_millis: 0,
                deleted_at_millis: None,
            })
            .unwrap();
        let t2 = db
            .save_task(&Task {
                id: 0,
                title: "Second".into(),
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
                created_at_millis: 200,
                sort_order: 1,
                sync_id: String::new(),
                updated_at_millis: 0,
                deleted_at_millis: None,
            })
            .unwrap();

        db.update_task_sort_orders(&[t2, t1]).unwrap();
        db.increment_task_pomodoro(t1).unwrap();
        db.increment_task_pomodoro(t1).unwrap();

        let all = db.get_all_tasks().unwrap();
        assert_eq!(all[0].id, t2);
        assert_eq!(all[0].sort_order, 0);
        assert_eq!(all[1].id, t1);
        assert_eq!(all[1].sort_order, 1);
        assert_eq!(all[1].completed_pomodoros, 2);
    }

    #[test]
    fn tracks_habit_quantity_progress_and_note_trash_lifecycle() {
        let db = Database::open_in_memory().expect("in-memory db");
        let hid = db
            .save_habit(&Habit {
                id: 0,
                name: "Água".into(),
                frequency_type: HabitFrequencyType::Daily,
                days_mask: 127,
                target_per_week: 7,
                reminder_hour: None,
                reminder_minute: None,
                created_at_millis: 0,
                section: HabitSection::Morning,
                start_epoch_day: Some(20000),
                goal_days: Some(30),
                daily_target_count: 8,
                unit_label: "copos".into(),
                sync_id: String::new(),
                updated_at_millis: 0,
                deleted_at_millis: None,
            })
            .unwrap();

        db.set_habit_progress(hid, 20000, 3).unwrap();
        assert_eq!(db.get_all_habit_logs().unwrap()[0].progress_count, 3);
        db.set_habit_progress(hid, 20000, 8).unwrap();
        assert_eq!(db.get_all_habit_logs().unwrap()[0].progress_count, 8);
        db.set_habit_progress(hid, 20000, 0).unwrap();
        assert!(db.get_all_habit_logs().unwrap().is_empty());

        let nid = db
            .save_note(&Note {
                id: 0,
                title: "Rascunho".into(),
                content: "conteúdo ç ã é".into(),
                tags: "pessoal".into(),
                is_pinned: false,
                is_locked: false,
                deleted_at_millis: None,
                created_at_millis: 100,
                updated_at_millis: 100,
                sync_id: String::new(),
            })
            .unwrap();
        let mut note = db.get_all_notes().unwrap().into_iter().next().unwrap();
        note.deleted_at_millis = Some(500);
        db.save_note(&note).unwrap();
        assert_eq!(db.get_all_notes().unwrap()[0].deleted_at_millis, Some(500));

        note.deleted_at_millis = None;
        db.save_note(&note).unwrap();
        assert!(db.get_all_notes().unwrap()[0].deleted_at_millis.is_none());

        db.delete_note_permanently(nid).unwrap();
        assert!(db.get_all_notes().unwrap().is_empty());
    }

    #[test]
    fn saves_and_deletes_smart_filters() {
        let db = Database::open_in_memory().expect("in-memory db");
        let sf_id = db
            .save_smart_filter(&SmartFilter {
                id: 0,
                name: "Hoje Alta".into(),
                priority_level: Some(3),
                tag_filter: String::new(),
                due_window: SmartFilterDueWindow::Today,
                created_at_millis: 0,
                sync_id: String::new(),
                deleted_at_millis: None,
            })
            .unwrap();
        assert_eq!(db.get_all_smart_filters().unwrap().len(), 1);
        db.delete_smart_filter(sf_id).unwrap();
        assert!(db.get_all_smart_filters().unwrap().is_empty());
    }
}
