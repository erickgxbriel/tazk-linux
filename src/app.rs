use std::collections::HashSet;
use std::time::Duration;

use chrono::{Local, Timelike, Utc};
use gpui::prelude::*;
use gpui::{div, px, Context, FocusHandle, KeyDownEvent, Task as GpuiTask, Window};

use crate::data::backup;
use crate::data::db::Database;
use crate::data::prefs::{FocusAlertMode, Language, UserPrefs};
use crate::domain::focus_engine::{FocusAlertEvent, FocusTimerEngine};
use crate::domain::markdown::toggle_checklist_line;
use crate::domain::recurrence::{next_due_epoch_day, today_epoch_day};
use crate::domain::reminders::{
    collect_due_habit_reminders, collect_due_reminders, prune_old_reminders, ReminderKey,
};
use crate::i18n::strings;
use crate::model::{
    FocusMode, FocusSession, Habit, HabitFrequencyType, HabitLog, HabitSection, Note, SmartFilter,
    SmartFilterDueWindow, Subtask, Task, TaskPriority, TaskRecurrenceRule,
};
use crate::theme::{ActiveTheme as _, Theme, WindowBlur};
use crate::ui;
use crate::ui::motion::Rising as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Tasks,
    Calendar,
    Focus,
    Habits,
    Notes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TaskFilter {
    #[default]
    Inbox,
    Today,
    Completed,
    Smart(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Overlay {
    TaskEditor,
    SmartFilterEditor,
    HabitEditor,
    HabitsOverview,
    FocusTaskPicker,
    NoteEditor,
    Search,
    Stats,
    Settings,
    Shortcuts,
}

#[derive(Debug, Clone, Default)]
pub struct TaskDraft {
    pub editing_id: Option<i64>,
    pub title: String,
    pub notes: String,
    pub tags: String,
    pub is_alarm: bool,
    pub priority: TaskPriority,
    pub due_date_epoch_day: Option<i64>,
    pub due_time_minutes: Option<i32>,
    pub duration_text: String,
    pub estimated_pomodoros_text: String,
    pub reminder_offsets_text: String,
    pub recurrence_rule: TaskRecurrenceRule,
    pub subtasks: Vec<Subtask>,
    pub new_subtask_title: String,
}

#[derive(Debug, Clone, Default)]
pub struct SmartFilterDraft {
    pub name: String,
    pub priority_level: Option<i32>,
    pub tag_filter: String,
    pub due_window: SmartFilterDueWindow,
}

#[derive(Debug, Clone)]
pub struct HabitDraft {
    pub editing_id: Option<i64>,
    pub name: String,
    pub frequency_type: HabitFrequencyType,
    pub days_mask: i32,
    pub target_per_week: i32,
    pub section: HabitSection,
    pub daily_target_count: i32,
    pub goal_days_text: String,
    pub unit_label: String,
    pub reminder_time_minutes: Option<i32>,
}

impl Default for HabitDraft {
    fn default() -> Self {
        Self {
            editing_id: None,
            name: String::new(),
            frequency_type: HabitFrequencyType::Daily,
            days_mask: 0b111_1111,
            target_per_week: 5,
            section: HabitSection::Anytime,
            daily_target_count: 1,
            goal_days_text: String::new(),
            unit_label: String::new(),
            reminder_time_minutes: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct NoteDraft {
    pub editing_id: Option<i64>,
    pub title: String,
    pub content: String,
    pub tags: String,
    pub is_pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextTarget {
    Task(i64),
    Habit(i64),
    Note { id: i64, in_trash: bool },
}

#[derive(Debug, Clone)]
pub struct ContextMenuState {
    pub target: ContextTarget,
    pub position: gpui::Point<gpui::Pixels>,
}

pub struct TazkApp {
    pub db: Database,
    pub prefs: UserPrefs,

    pub active_tab: Tab,
    pub task_filter: TaskFilter,
    pub overlay: Option<Overlay>,
    pub date_picker: Option<crate::ui::components::date_time_picker::DatePickerDraft>,
    pub habit_time_picker_open: bool,
    pub context_menu: Option<ContextMenuState>,
    pub view_generation: u64,

    pub tasks: Vec<Task>,
    pub subtasks: Vec<Subtask>,
    pub notes: Vec<Note>,
    pub smart_filters: Vec<SmartFilter>,
    pub habits: Vec<Habit>,
    pub habit_logs: Vec<HabitLog>,
    pub focus_sessions: Vec<FocusSession>,

    pub task_draft: TaskDraft,
    pub smart_filter_draft: SmartFilterDraft,
    pub habit_draft: HabitDraft,
    pub note_draft: NoteDraft,
    pub note_undo_stack: Vec<String>,
    pub note_redo_stack: Vec<String>,
    pub note_select_all_target: Option<&'static str>,
    pub note_active_line: usize,
    pub note_scroll_handle: gpui::ScrollHandle,

    pub selected_calendar_day: i64,
    pub calendar_month_mode: bool,
    pub habits_compact_mode: bool,
    pub notes_grid_layout: bool,
    pub notes_show_trash: bool,

    pub focus_engine: FocusTimerEngine,
    pub search_query: String,
    pub status_message: Option<String>,
    pub undo_toast: Option<UndoToast>,
    pub fired_reminders: HashSet<ReminderKey>,
    syncthing_last_sig: Option<u64>,
    syncthing_last_check: Option<std::time::Instant>,
    last_tray_status: crate::tray::TrayStatus,

    // Focus handles
    pub root_focus: FocusHandle,
    pub task_title_focus: FocusHandle,
    pub task_notes_focus: FocusHandle,
    pub task_tags_focus: FocusHandle,
    pub task_duration_focus: FocusHandle,
    pub task_pomo_focus: FocusHandle,
    pub task_reminders_focus: FocusHandle,
    pub subtask_focus: FocusHandle,
    pub sf_name_focus: FocusHandle,
    pub sf_tag_focus: FocusHandle,
    pub habit_name_focus: FocusHandle,
    pub habit_unit_focus: FocusHandle,
    pub habit_goal_focus: FocusHandle,
    pub note_title_focus: FocusHandle,
    pub note_content_focus: FocusHandle,
    pub note_tags_focus: FocusHandle,
    pub search_focus: FocusHandle,
    pub user_name_focus: FocusHandle,

    _tick_task: GpuiTask<()>,
}

impl TazkApp {
    pub fn new(prefs: UserPrefs, cx: &mut Context<Self>) -> Self {
        crate::tray::set_close_to_tray(prefs.close_to_tray);
        let db = Database::open_default()
            .unwrap_or_else(|_| Database::open_in_memory().expect("in-memory sqlite"));

        let tasks = db.get_all_tasks().unwrap_or_default();
        let subtasks = db.get_all_subtasks().unwrap_or_default();
        let notes = db.get_all_notes().unwrap_or_default();
        let smart_filters = db.get_all_smart_filters().unwrap_or_default();
        let habits = db.get_all_habits().unwrap_or_default();
        let habit_logs = db.get_all_habit_logs().unwrap_or_default();
        let focus_sessions = db.get_all_focus_sessions().unwrap_or_default();

        let root_focus = cx.focus_handle();

        let tick_task = spawn_tick_loop(cx);

        let calendar_month_mode = prefs.calendar_month_mode;
        let habits_compact_mode = prefs.habits_compact_mode;
        let notes_grid_layout = prefs.notes_grid_layout;

        Self {
            db,
            prefs,
            active_tab: Tab::Tasks,
            task_filter: TaskFilter::Inbox,
            overlay: None,
            date_picker: None,
            habit_time_picker_open: false,
            context_menu: None,
            view_generation: 0,
            tasks,
            subtasks,
            notes,
            smart_filters,
            habits,
            habit_logs,
            focus_sessions,
            task_draft: TaskDraft::default(),
            smart_filter_draft: SmartFilterDraft::default(),
            habit_draft: HabitDraft::default(),
            note_draft: NoteDraft::default(),
            note_undo_stack: Vec::new(),
            note_redo_stack: Vec::new(),
            note_select_all_target: None,
            note_active_line: 0,
            note_scroll_handle: gpui::ScrollHandle::new(),
            selected_calendar_day: today_epoch_day(),
            calendar_month_mode,
            habits_compact_mode,
            notes_grid_layout,
            notes_show_trash: false,
            focus_engine: FocusTimerEngine::default(),
            search_query: String::new(),
            status_message: None,
            undo_toast: None,
            fired_reminders: HashSet::new(),
            syncthing_last_sig: None,
            syncthing_last_check: None,
            last_tray_status: crate::tray::TrayStatus::default(),
            root_focus,
            task_title_focus: cx.focus_handle(),
            task_notes_focus: cx.focus_handle(),
            task_tags_focus: cx.focus_handle(),
            task_duration_focus: cx.focus_handle(),
            task_pomo_focus: cx.focus_handle(),
            task_reminders_focus: cx.focus_handle(),
            subtask_focus: cx.focus_handle(),
            sf_name_focus: cx.focus_handle(),
            sf_tag_focus: cx.focus_handle(),
            habit_name_focus: cx.focus_handle(),
            habit_unit_focus: cx.focus_handle(),
            habit_goal_focus: cx.focus_handle(),
            note_title_focus: cx.focus_handle(),
            note_content_focus: cx.focus_handle(),
            note_tags_focus: cx.focus_handle(),
            search_focus: cx.focus_handle(),
            user_name_focus: cx.focus_handle(),
            _tick_task: tick_task,
        }
    }

    pub fn attach_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.root_focus.focus(window, cx);
        crate::tray::register_window(window, cx);
        cx.notify();
    }

    pub fn reload_data(&mut self) {
        self.tasks = self.db.get_all_tasks().unwrap_or_default();
        self.subtasks = self.db.get_all_subtasks().unwrap_or_default();
        self.notes = self.db.get_all_notes().unwrap_or_default();
        self.smart_filters = self.db.get_all_smart_filters().unwrap_or_default();
        self.habits = self.db.get_all_habits().unwrap_or_default();
        self.habit_logs = self.db.get_all_habit_logs().unwrap_or_default();
        self.focus_sessions = self.db.get_all_focus_sessions().unwrap_or_default();
    }

    pub fn apply_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prefs.window_opacity = self.prefs.clamped_opacity();
        let _ = self.prefs.save();
        let new_theme = Theme::from_prefs(&self.prefs);
        let bg = new_theme.window_background();
        cx.set_global(new_theme);
        window.set_background_appearance(bg);
        WindowBlur::update(window, cx);
        cx.notify();
    }

    pub fn select_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.active_tab != tab {
            self.active_tab = tab;
            self.view_generation = self.view_generation.wrapping_add(1);
        }
        self.overlay = None;
        self.context_menu = None;
        cx.notify();
    }

    pub fn set_task_filter(&mut self, filter: TaskFilter, cx: &mut Context<Self>) {
        if self.task_filter != filter {
            self.task_filter = filter;
            self.view_generation = self.view_generation.wrapping_add(1);
        }
        cx.notify();
    }

    pub fn open_overlay(&mut self, overlay: Overlay, window: &mut Window, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.overlay = Some(overlay.clone());
        match overlay {
            Overlay::Search => self.search_focus.focus(window, cx),
            Overlay::TaskEditor => self.task_title_focus.focus(window, cx),
            Overlay::SmartFilterEditor => self.sf_name_focus.focus(window, cx),
            Overlay::HabitEditor => self.habit_name_focus.focus(window, cx),
            Overlay::NoteEditor => self.note_title_focus.focus(window, cx),
            _ => {}
        }
        cx.notify();
    }

    pub fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.overlay = None;
        self.date_picker = None;
        self.habit_time_picker_open = false;
        self.context_menu = None;
        self.status_message = None;
        self.root_focus.focus(window, cx);
        cx.notify();
    }

    pub fn open_context_menu(
        &mut self,
        target: ContextTarget,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = Some(ContextMenuState { target, position });
        cx.notify();
    }

    pub fn close_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.context_menu.take().is_some() {
            cx.notify();
        }
    }

    // --- Task actions ---

    pub fn open_new_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let default_date = if self.task_filter == TaskFilter::Today {
            Some(today_epoch_day())
        } else {
            None
        };
        self.task_draft = TaskDraft {
            due_date_epoch_day: default_date,
            ..Default::default()
        };
        self.date_picker = None;
        self.open_overlay(Overlay::TaskEditor, window, cx);
    }

    pub fn open_edit_task(&mut self, task_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(task) = self.tasks.iter().find(|t| t.id == task_id).cloned() {
            let subtasks = self
                .subtasks
                .iter()
                .filter(|st| st.task_id == task_id)
                .cloned()
                .collect();

            self.task_draft = TaskDraft {
                editing_id: Some(task.id),
                title: task.title,
                notes: task.notes,
                tags: task.tags,
                is_alarm: task.is_alarm,
                priority: task.priority,
                due_date_epoch_day: task.due_date_epoch_day,
                due_time_minutes: task.due_time_minutes,
                duration_text: task
                    .duration_minutes
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                estimated_pomodoros_text: task
                    .estimated_pomodoros
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                reminder_offsets_text: task.reminder_offsets_minutes,
                recurrence_rule: task.recurrence_rule,
                subtasks,
                new_subtask_title: String::new(),
            };
            self.date_picker = None;
            self.open_overlay(Overlay::TaskEditor, window, cx);
        }
    }

    pub fn add_draft_subtask(&mut self, cx: &mut Context<Self>) {
        let title = self.task_draft.new_subtask_title.trim().to_string();
        if !title.is_empty() {
            let order = self.task_draft.subtasks.len() as i32;
            self.task_draft.subtasks.push(Subtask {
                id: 0,
                task_id: self.task_draft.editing_id.unwrap_or(0),
                title,
                is_completed: false,
                position: order,
            });
            self.task_draft.new_subtask_title.clear();
            cx.notify();
        }
    }

    pub fn save_task_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.task_draft.title.trim().to_string();
        if title.is_empty() {
            return;
        }
        let now = Utc::now().timestamp_millis();
        let due_date_epoch_day = self.task_draft.due_date_epoch_day;
        let due_time_minutes = self.task_draft.due_time_minutes;
        let duration_minutes = self
            .task_draft
            .duration_text
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|&v| v > 0);
        let estimated_pomodoros = self
            .task_draft
            .estimated_pomodoros_text
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|&v| v > 0);

        let existing = self
            .task_draft
            .editing_id
            .and_then(|id| self.tasks.iter().find(|t| t.id == id));

        let task = Task {
            id: self.task_draft.editing_id.unwrap_or(0),
            title,
            notes: self.task_draft.notes.clone(),
            tags: self.task_draft.tags.trim().to_string(),
            is_alarm: self.task_draft.is_alarm,
            is_completed: existing.map(|t| t.is_completed).unwrap_or(false),
            priority: self.task_draft.priority,
            due_date_epoch_day,
            due_time_minutes,
            duration_minutes,
            reminder_offsets_minutes: self.task_draft.reminder_offsets_text.trim().to_string(),
            estimated_pomodoros,
            completed_pomodoros: existing.map(|t| t.completed_pomodoros).unwrap_or(0),
            recurrence_rule: self.task_draft.recurrence_rule,
            created_at_millis: existing.map(|t| t.created_at_millis).unwrap_or(now),
            completed_at_millis: existing.and_then(|t| t.completed_at_millis),
            sort_order: existing.map(|t| t.sort_order).unwrap_or(0),
            sync_id: existing.map(|t| t.sync_id.clone()).unwrap_or_default(),
            updated_at_millis: now,
            deleted_at_millis: None,
        };

        if let Ok(saved_id) = self.db.save_task(&task) {
            let _ = self
                .db
                .replace_subtasks_for_task(saved_id, &self.task_draft.subtasks);
            self.reload_data();
        }
        self.close_overlay(window, cx);
    }

    pub fn delete_task(&mut self, task_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let msg = strings(self.prefs.language).toast_task_deleted;
        let _ = self.db.soft_delete_task(task_id);
        self.show_undo_toast(UndoAction::Task(task_id), msg);
        self.reload_data();
        if self.overlay == Some(Overlay::TaskEditor) {
            self.close_overlay(window, cx);
        } else {
            cx.notify();
        }
    }

    pub fn reorder_task_by_delta(
        &mut self,
        task_id: i64,
        visible_ids: &[i64],
        delta: isize,
        cx: &mut Context<Self>,
    ) {
        let Some(pos) = visible_ids.iter().position(|&id| id == task_id) else {
            return;
        };
        let target = pos as isize + delta;
        if target < 0 || target >= visible_ids.len() as isize {
            return;
        }
        let mut new_order = visible_ids.to_vec();
        new_order.swap(pos, target as usize);
        let _ = self.db.update_task_sort_orders(&new_order);
        self.reload_data();
        cx.notify();
    }

    pub fn toggle_subtask_completed(
        &mut self,
        subtask_id: i64,
        completed: bool,
        cx: &mut Context<Self>,
    ) {
        let mut parent_task_id = None;
        if let Some(st) = self.subtasks.iter_mut().find(|s| s.id == subtask_id) {
            st.is_completed = completed;
            parent_task_id = Some(st.task_id);
            let _ = self.db.set_subtask_completed(subtask_id, completed);
        }
        if let Some(tid) = parent_task_id {
            if let Some(task) = self.tasks.iter_mut().find(|t| t.id == tid) {
                task.updated_at_millis = Utc::now().timestamp_millis();
                let _ = self.db.save_task(task);
            }
            cx.notify();
        }
    }

    pub fn toggle_task_completed(&mut self, task_id: i64, completed: bool, cx: &mut Context<Self>) {
        if let Some(mut task) = self.tasks.iter().find(|t| t.id == task_id).cloned() {
            let now = Utc::now().timestamp_millis();
            task.is_completed = completed;
            task.completed_at_millis = if completed { Some(now) } else { None };
            task.updated_at_millis = now;
            let _ = self.db.save_task(&task);

            if completed && task.recurrence_rule != TaskRecurrenceRule::None {
                let base_day = task.due_date_epoch_day.unwrap_or_else(today_epoch_day);
                let next_day = next_due_epoch_day(base_day, task.recurrence_rule);
                let next_task = Task {
                    id: 0,
                    title: task.title,
                    notes: task.notes,
                    tags: task.tags,
                    is_alarm: task.is_alarm,
                    is_completed: false,
                    priority: task.priority,
                    due_date_epoch_day: next_day,
                    due_time_minutes: task.due_time_minutes,
                    duration_minutes: task.duration_minutes,
                    reminder_offsets_minutes: task.reminder_offsets_minutes,
                    estimated_pomodoros: task.estimated_pomodoros,
                    completed_pomodoros: 0,
                    recurrence_rule: task.recurrence_rule,
                    created_at_millis: now,
                    completed_at_millis: None,
                    sort_order: task.sort_order,
                    sync_id: String::new(),
                    updated_at_millis: now,
                    deleted_at_millis: None,
                };
                let _ = self.db.save_task(&next_task);
            }
            self.reload_data();
            cx.notify();
        }
    }

    pub fn convert_task_to_note(
        &mut self,
        task_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(task) = self.tasks.iter().find(|t| t.id == task_id).cloned() {
            let now = Utc::now().timestamp_millis();
            let note = Note {
                id: 0,
                title: task.title,
                content: task.notes,
                tags: task.tags,
                is_pinned: false,
                is_locked: false,
                deleted_at_millis: None,
                created_at_millis: now,
                updated_at_millis: now,
                sync_id: String::new(),
            };
            let _ = self.db.save_note(&note);
            self.reload_data();
            self.close_overlay(window, cx);
            self.select_tab(Tab::Notes, cx);
        }
    }

    pub fn postpone_overdue(&mut self, cx: &mut Context<Self>) {
        let _ = self.db.postpone_overdue_to_today(today_epoch_day());
        self.reload_data();
        cx.notify();
    }

    pub fn start_focus_from_task(&mut self, task_id: i64, cx: &mut Context<Self>) {
        let title = self
            .tasks
            .iter()
            .find(|t| t.id == task_id)
            .map(|t| t.title.clone());
        self.focus_engine.link_task(Some(task_id), title);
        self.select_tab(Tab::Focus, cx);
    }

    // --- Smart Filters ---

    pub fn save_smart_filter_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.smart_filter_draft.name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let sf = SmartFilter {
            id: 0,
            name,
            priority_level: self.smart_filter_draft.priority_level,
            tag_filter: self.smart_filter_draft.tag_filter.trim().to_string(),
            due_window: self.smart_filter_draft.due_window,
            created_at_millis: Utc::now().timestamp_millis(),
            sync_id: String::new(),
            deleted_at_millis: None,
        };
        if let Ok(id) = self.db.save_smart_filter(&sf) {
            self.reload_data();
            self.task_filter = TaskFilter::Smart(id);
        }
        self.smart_filter_draft = SmartFilterDraft::default();
        self.close_overlay(window, cx);
    }

    pub fn delete_smart_filter(&mut self, filter_id: i64, cx: &mut Context<Self>) {
        let _ = self.db.soft_delete_smart_filter(filter_id);
        if self.task_filter == TaskFilter::Smart(filter_id) {
            self.task_filter = TaskFilter::Inbox;
        }
        self.reload_data();
        cx.notify();
    }

    // --- Tick (Focus + Local Reminders) ---

    pub fn on_tick(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;

        // Check local task and habit reminders (with catch-up window and daily pruning)
        let today = today_epoch_day();
        prune_old_reminders(&mut self.fired_reminders, today);
        let now_minutes = current_minutes_of_day(Local::now());
        let s = strings(self.prefs.language);
        let open_tx = crate::tray::action_sender(cx);
        for item in collect_pending_notifications(
            &self.tasks,
            &self.habits,
            &self.habit_logs,
            today,
            now_minutes,
            &mut self.fired_reminders,
        ) {
            spawn_action_notification(
                item,
                None,
                s.tray_open,
                s.notif_complete,
                s.notif_snooze_10m,
                s.notif_mark_done,
                open_tx.clone(),
            );
        }

        // Lightweight Syncthing watcher: check peer file signature every 15s
        if !self.prefs.syncthing_dir.trim().is_empty() {
            let should_check = self
                .syncthing_last_check
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(15));
            if should_check {
                self.syncthing_last_check = Some(std::time::Instant::now());
                let dir = self.prefs.syncthing_dir.trim().to_string();
                let sig = crate::data::sync::folder_peer_signature(std::path::Path::new(&dir));
                if let Some(sig) = sig {
                    if self.syncthing_last_sig != Some(sig) {
                        self.syncthing_last_sig = Some(sig);
                        if let Ok(local) = self.db.export_snapshot() {
                            if let Ok((merged, peers)) = crate::data::sync::sync_with_folder(
                                std::path::Path::new(&dir),
                                &local,
                            ) {
                                if peers > 0 {
                                    let _ = self.db.import_snapshot(&merged);
                                    self.reload_data();
                                    changed = true;
                                }
                            }
                        }
                    }
                }
            }
        }

        if self.focus_engine.is_ticking() {
            let now = Utc::now().timestamp_millis();
            let (session, alert) = self.focus_engine.tick_one_second(
                now,
                self.prefs.auto_start_break,
                self.prefs.auto_start_next_pomodoro,
            );
            if let Some(s) = session {
                if s.is_completed && s.mode == FocusMode::Pomodoro {
                    if let Some(tid) = s.task_id {
                        let _ = self.db.increment_task_pomodoro(tid);
                    }
                }
                let _ = self.db.save_focus_session(&s);
                self.reload_data();
            }
            if let Some(ev) = alert {
                self.send_focus_notification(ev, cx);
            }
            self.sync_tray_status(cx);
            changed = true;
        }

        if self
            .undo_toast
            .as_ref()
            .is_some_and(|t| std::time::Instant::now() >= t.expires_at)
        {
            self.undo_toast = None;
            changed = true;
        }

        if changed {
            cx.notify();
        }
    }

    fn sync_tray_status(&mut self, cx: &gpui::App) {
        let next = crate::tray::build_tray_status(&self.focus_engine, self.prefs.language);
        if next != self.last_tray_status {
            self.last_tray_status = next.clone();
            crate::tray::update_tray_status(next, cx);
        }
    }

    fn send_focus_notification(&self, ev: FocusAlertEvent, cx: &gpui::App) {
        if self.prefs.focus_alert_mode == FocusAlertMode::Silent {
            return;
        }
        let s = strings(self.prefs.language);
        let (summary, body) = match ev {
            FocusAlertEvent::FocusDone {
                focus_minutes,
                break_minutes,
            } => (
                s.focus_done_title,
                format!(
                    "{focus_minutes} min · {break_minutes} {}",
                    s.focus_break_short
                ),
            ),
            FocusAlertEvent::BreakDone => (s.break_done_title, s.focus_ready.to_string()),
        };
        let sound =
            (self.prefs.focus_alert_mode == FocusAlertMode::SoundAndNotify).then_some("complete");
        if sound.is_some() {
            play_focus_complete_sound();
        }
        spawn_clickable_notification(
            summary.to_string(),
            body,
            sound,
            s.tray_open,
            crate::tray::action_sender(cx),
        );
    }

    pub fn focus_set_mode(&mut self, mode: FocusMode, cx: &mut Context<Self>) {
        self.focus_engine.set_mode(mode);
        cx.notify();
    }

    pub fn focus_select_preset(&mut self, focus_min: i32, break_min: i32, cx: &mut Context<Self>) {
        self.focus_engine.select_preset(focus_min, break_min);
        cx.notify();
    }

    pub fn next_tick_interval(&self) -> Duration {
        if self.focus_engine.is_ticking() {
            Duration::from_secs(1)
        } else {
            Duration::from_secs(15)
        }
    }

    pub fn focus_toggle_play(&mut self, cx: &mut Context<Self>) {
        self.focus_engine
            .toggle_play_pause(Utc::now().timestamp_millis());
        if self.focus_engine.is_ticking() {
            self._tick_task = spawn_tick_loop(cx);
        }
        self.sync_tray_status(cx);
        cx.notify();
    }

    pub fn focus_stop_and_save(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self
            .focus_engine
            .stop_and_save(Utc::now().timestamp_millis())
        {
            let _ = self.db.save_focus_session(&session);
            self.reload_data();
        }
        self.sync_tray_status(cx);
        cx.notify();
    }

    // --- Habit actions ---

    pub fn open_new_habit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.habit_draft = HabitDraft::default();
        self.habit_time_picker_open = false;
        self.open_overlay(Overlay::HabitEditor, window, cx);
    }

    pub fn open_edit_habit(&mut self, habit_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(habit) = self.habits.iter().find(|h| h.id == habit_id).cloned() {
            self.habit_draft = HabitDraft {
                editing_id: Some(habit.id),
                name: habit.name,
                frequency_type: habit.frequency_type,
                days_mask: habit.days_mask,
                target_per_week: habit.target_per_week,
                section: habit.section,
                daily_target_count: habit.daily_target_count.max(1),
                goal_days_text: habit.goal_days.map(|d| d.to_string()).unwrap_or_default(),
                unit_label: habit.unit_label,
                reminder_time_minutes: match (habit.reminder_hour, habit.reminder_minute) {
                    (Some(h), Some(m)) => Some(h * 60 + m),
                    _ => None,
                },
            };
            self.habit_time_picker_open = false;
            self.open_overlay(Overlay::HabitEditor, window, cx);
        }
    }

    pub fn save_habit_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.habit_draft.name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let now = Utc::now().timestamp_millis();
        let existing = self
            .habit_draft
            .editing_id
            .and_then(|id| self.habits.iter().find(|h| h.id == id));
        let goal_days = self
            .habit_draft
            .goal_days_text
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|&v| v > 0);

        let rem_mins = self.habit_draft.reminder_time_minutes;
        let habit = Habit {
            id: self.habit_draft.editing_id.unwrap_or(0),
            name,
            frequency_type: self.habit_draft.frequency_type,
            days_mask: self.habit_draft.days_mask,
            target_per_week: self.habit_draft.target_per_week,
            reminder_hour: rem_mins.map(|m| m / 60),
            reminder_minute: rem_mins.map(|m| m % 60),
            created_at_millis: existing.map(|h| h.created_at_millis).unwrap_or(now),
            section: self.habit_draft.section,
            start_epoch_day: existing
                .and_then(|h| h.start_epoch_day)
                .or(Some(today_epoch_day())),
            goal_days,
            daily_target_count: self.habit_draft.daily_target_count.max(1),
            unit_label: self.habit_draft.unit_label.trim().to_string(),
            sync_id: existing.map(|h| h.sync_id.clone()).unwrap_or_default(),
            updated_at_millis: now,
            deleted_at_millis: None,
        };
        let _ = self.db.save_habit(&habit);
        self.reload_data();
        self.close_overlay(window, cx);
    }

    pub fn delete_habit(&mut self, habit_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let msg = strings(self.prefs.language).toast_habit_deleted;
        let _ = self.db.soft_delete_habit(habit_id);
        self.show_undo_toast(UndoAction::Habit(habit_id), msg);
        self.reload_data();
        if self.overlay == Some(Overlay::HabitEditor) {
            self.close_overlay(window, cx);
        } else {
            cx.notify();
        }
    }

    pub fn toggle_habit_today(&mut self, habit_id: i64, epoch_day: i64, cx: &mut Context<Self>) {
        let already = self
            .habit_logs
            .iter()
            .any(|l| l.habit_id == habit_id && l.epoch_day == epoch_day);
        let _ = self.db.set_habit_completed(habit_id, epoch_day, !already);
        self.reload_data();
        cx.notify();
    }

    pub fn step_habit_progress(
        &mut self,
        habit_id: i64,
        epoch_day: i64,
        delta: i32,
        cx: &mut Context<Self>,
    ) {
        let current = self
            .habit_logs
            .iter()
            .find(|l| l.habit_id == habit_id && l.epoch_day == epoch_day)
            .map(|l| l.progress_count)
            .unwrap_or(0);
        let next = (current + delta).max(0);
        let _ = self.db.set_habit_progress(habit_id, epoch_day, next);
        self.reload_data();
        cx.notify();
    }

    // --- Notes actions ---

    pub fn open_new_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.note_draft = NoteDraft::default();
        self.note_undo_stack.clear();
        self.note_redo_stack.clear();
        self.note_select_all_target = None;
        self.note_active_line = 0;
        self.note_scroll_handle
            .set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
        self.open_overlay(Overlay::NoteEditor, window, cx);
    }

    pub fn open_edit_note(&mut self, note_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(note) = self.notes.iter().find(|n| n.id == note_id).cloned() {
            let line_count = note.content.split('\n').count();
            self.note_draft = NoteDraft {
                editing_id: Some(note.id),
                title: note.title,
                content: note.content,
                tags: note.tags,
                is_pinned: note.is_pinned,
            };
            self.note_undo_stack.clear();
            self.note_redo_stack.clear();
            self.note_select_all_target = None;
            self.note_active_line = line_count.saturating_sub(1);
            self.open_overlay(Overlay::NoteEditor, window, cx);
        }
    }

    pub fn note_lines_mut_helper(content: &str) -> Vec<String> {
        if content.is_empty() {
            vec![String::new()]
        } else {
            content.split('\n').map(|s| s.to_string()).collect()
        }
    }

    pub fn note_move_active_line(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.note_draft.content.split('\n').count().max(1);
        let cur = self.note_active_line.min(count - 1) as isize;
        self.note_active_line = (cur + delta).clamp(0, (count - 1) as isize) as usize;
        if self.note_active_line == count - 1 {
            self.note_scroll_handle.scroll_to_bottom();
        } else if self.note_active_line == 0 {
            self.note_scroll_handle
                .set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
        }
        cx.notify();
    }

    pub fn push_note_undo(&mut self) {
        if self.note_undo_stack.last().map(String::as_str) != Some(self.note_draft.content.as_str())
        {
            self.note_undo_stack.push(self.note_draft.content.clone());
            if self.note_undo_stack.len() > 64 {
                self.note_undo_stack.remove(0);
            }
            self.note_redo_stack.clear();
        }
    }

    pub fn note_undo(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.note_undo_stack.pop() {
            self.note_redo_stack.push(self.note_draft.content.clone());
            self.note_draft.content = prev;
            let max_idx = self
                .note_draft
                .content
                .split('\n')
                .count()
                .saturating_sub(1);
            self.note_active_line = self.note_active_line.min(max_idx);
            cx.notify();
        }
    }

    pub fn note_redo(&mut self, cx: &mut Context<Self>) {
        if let Some(next) = self.note_redo_stack.pop() {
            self.note_undo_stack.push(self.note_draft.content.clone());
            self.note_draft.content = next;
            let max_idx = self
                .note_draft
                .content
                .split('\n')
                .count()
                .saturating_sub(1);
            self.note_active_line = self.note_active_line.min(max_idx);
            cx.notify();
        }
    }

    /// Smart Android-style Enter at `note_active_line`: continues checklists, bullets,
    /// numbered lists, and quotes, or exits the list cleanly when pressed on an empty list line.
    pub fn note_smart_enter(&mut self, cx: &mut Context<Self>) {
        self.push_note_undo();
        let mut lines = Self::note_lines_mut_helper(&self.note_draft.content);
        let idx = self.note_active_line.min(lines.len() - 1);
        let current = lines[idx].clone();
        let numbered_prefix = parse_numbered_prefix(&current);

        if current == "- [ ] "
            || current == "- [x] "
            || current == "- "
            || current == "> "
            || numbered_prefix.is_some_and(|(_, rest)| rest.is_empty())
        {
            lines[idx].clear();
        } else if current.starts_with("- [ ] ") || current.starts_with("- [x] ") {
            lines.insert(idx + 1, "- [ ] ".to_string());
            self.note_active_line = idx + 1;
        } else if let Some((num, _)) = numbered_prefix {
            lines.insert(idx + 1, format!("{}. ", num + 1));
            self.note_active_line = idx + 1;
        } else if current.starts_with("- ") || current.starts_with("* ") {
            lines.insert(idx + 1, "- ".to_string());
            self.note_active_line = idx + 1;
        } else if current.starts_with("> ") {
            lines.insert(idx + 1, "> ".to_string());
            self.note_active_line = idx + 1;
        } else {
            lines.insert(idx + 1, String::new());
            self.note_active_line = idx + 1;
        }
        self.note_draft.content = lines.join("\n");
        let max_idx = lines.len().saturating_sub(1);
        if self.note_active_line >= max_idx.saturating_sub(1) {
            self.note_scroll_handle.scroll_to_bottom();
        }
        cx.notify();
    }

    /// Handles Backspace/typing on `note_active_line`. When pressing Backspace on an empty line > 0,
    /// removes that line and moves focus up cleanly to the previous line.
    pub fn note_edit_active_line(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let key = ev.keystroke.key.as_str();
        let mut lines = Self::note_lines_mut_helper(&self.note_draft.content);
        let idx = self.note_active_line.min(lines.len() - 1);

        if key == "backspace" && lines[idx].is_empty() && idx > 0 {
            let prev = self.note_draft.content.clone();
            lines.remove(idx);
            self.note_active_line = idx - 1;
            self.note_draft.content = lines.join("\n");
            if self.note_undo_stack.last().map(String::as_str) != Some(prev.as_str()) {
                self.note_undo_stack.push(prev);
                self.note_redo_stack.clear();
            }
            return true;
        }

        let prev_content = self.note_draft.content.clone();
        let handled =
            crate::ui::components::text_field::apply_key_to_buffer(&mut lines[idx], ev, cx);
        if handled {
            let joined = lines.join("\n");
            if joined != prev_content {
                if self.note_undo_stack.last().map(String::as_str) != Some(prev_content.as_str()) {
                    self.note_undo_stack.push(prev_content);
                    if self.note_undo_stack.len() > 64 {
                        self.note_undo_stack.remove(0);
                    }
                    self.note_redo_stack.clear();
                }
                self.note_draft.content = joined;
                self.note_active_line = idx.min(lines.len() - 1);
                return true;
            }
        }
        false
    }

    /// Toggles the active line between plain text and a block style prefix.
    /// Passing `""` converts the line back to plain text (`Aa`).
    pub fn note_toggle_active_line_prefix(
        &mut self,
        prefix: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.push_note_undo();
        let mut lines = Self::note_lines_mut_helper(&self.note_draft.content);
        let idx = self.note_active_line.min(lines.len() - 1);

        if let Some(target) = lines.get_mut(idx) {
            let stripped = strip_block_prefix(target).to_string();
            if prefix.is_empty() || target.starts_with(prefix) {
                *target = stripped;
            } else {
                *target = format!("{prefix}{stripped}");
            }
        }
        self.note_draft.content = lines.join("\n");
        self.note_content_focus.focus(window, cx);
        cx.notify();
    }

    /// Wraps or unwraps the active line with an inline format marker (B, I, U, S, ==, `).
    pub fn note_toggle_active_line_wrap(
        &mut self,
        open: &'static str,
        close: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.push_note_undo();
        let mut lines = Self::note_lines_mut_helper(&self.note_draft.content);
        let idx = self.note_active_line.min(lines.len() - 1);

        if let Some(target) = lines.get_mut(idx) {
            let block_len = target.len() - strip_block_prefix(target).len();
            let block_prefix = target[..block_len].to_string();
            let body = target[block_len..].to_string();
            if body.starts_with(open)
                && body.ends_with(close)
                && body.len() >= open.len() + close.len()
            {
                let inner = &body[open.len()..body.len() - close.len()];
                *target = format!("{block_prefix}{inner}");
            } else {
                *target = format!("{block_prefix}{open}{body}{close}");
            }
        }
        self.note_draft.content = lines.join("\n");
        self.note_content_focus.focus(window, cx);
        cx.notify();
    }

    /// Inserts or closes a fenced code block (```) after the active line.
    pub fn note_toggle_code_block(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.push_note_undo();
        let mut lines = Self::note_lines_mut_helper(&self.note_draft.content);
        let idx = self.note_active_line.min(lines.len() - 1);
        lines.insert(idx + 1, "```".to_string());
        lines.insert(idx + 2, String::new());
        self.note_active_line = idx + 2;
        self.note_draft.content = lines.join("\n");
        self.note_content_focus.focus(window, cx);
        cx.notify();
    }

    pub fn save_note_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.note_draft.title.trim().is_empty() && self.note_draft.content.trim().is_empty() {
            return;
        }
        let now = Utc::now().timestamp_millis();
        let existing = self
            .note_draft
            .editing_id
            .and_then(|id| self.notes.iter().find(|n| n.id == id));
        let note = Note {
            id: self.note_draft.editing_id.unwrap_or(0),
            title: self.note_draft.title.trim().to_string(),
            content: self.note_draft.content.clone(),
            tags: self.note_draft.tags.trim().to_string(),
            is_pinned: self.note_draft.is_pinned,
            is_locked: false,
            deleted_at_millis: existing.and_then(|n| n.deleted_at_millis),
            created_at_millis: existing.map(|n| n.created_at_millis).unwrap_or(now),
            updated_at_millis: now,
            sync_id: existing.map(|n| n.sync_id.clone()).unwrap_or_default(),
        };
        let _ = self.db.save_note(&note);
        self.reload_data();
        self.close_overlay(window, cx);
    }

    pub fn toggle_note_pin(&mut self, note_id: i64, cx: &mut Context<Self>) {
        if let Some(mut note) = self.notes.iter().find(|n| n.id == note_id).cloned() {
            note.is_pinned = !note.is_pinned;
            note.updated_at_millis = Utc::now().timestamp_millis();
            let _ = self.db.save_note(&note);
            self.reload_data();
            cx.notify();
        }
    }

    pub fn toggle_note_checklist(&mut self, note_id: i64, line_idx: usize, cx: &mut Context<Self>) {
        if let Some(mut note) = self.notes.iter().find(|n| n.id == note_id).cloned() {
            note.content = toggle_checklist_line(&note.content, line_idx);
            note.updated_at_millis = Utc::now().timestamp_millis();
            let _ = self.db.save_note(&note);
            self.reload_data();
            cx.notify();
        }
    }

    pub fn soft_delete_note(&mut self, note_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mut note) = self.notes.iter().find(|n| n.id == note_id).cloned() {
            let msg = strings(self.prefs.language).toast_note_trashed;
            let now = Utc::now().timestamp_millis();
            note.deleted_at_millis = Some(now);
            note.updated_at_millis = now;
            let _ = self.db.save_note(&note);
            self.show_undo_toast(UndoAction::Note(note_id), msg);
            self.reload_data();
            if self.overlay == Some(Overlay::NoteEditor) {
                self.close_overlay(window, cx);
            } else {
                cx.notify();
            }
        }
    }

    pub fn show_undo_toast(&mut self, action: UndoAction, message: &'static str) {
        self.undo_toast = Some(UndoToast {
            action,
            message,
            expires_at: std::time::Instant::now() + Duration::from_secs(6),
        });
    }

    pub fn trigger_undo(&mut self, cx: &mut Context<Self>) {
        let Some(toast) = self.undo_toast.take() else {
            return;
        };
        match toast.action {
            UndoAction::Task(id) => {
                let _ = self.db.restore_task(id);
                self.reload_data();
            }
            UndoAction::Habit(id) => {
                let _ = self.db.restore_habit(id);
                self.reload_data();
            }
            UndoAction::Note(id) => {
                self.restore_note(id, cx);
                return;
            }
        }
        cx.notify();
    }

    pub fn restore_note(&mut self, note_id: i64, cx: &mut Context<Self>) {
        if let Some(mut note) = self.notes.iter().find(|n| n.id == note_id).cloned() {
            note.deleted_at_millis = None;
            note.updated_at_millis = Utc::now().timestamp_millis();
            let _ = self.db.save_note(&note);
            self.reload_data();
            cx.notify();
        }
    }

    pub fn delete_note_forever(&mut self, note_id: i64, cx: &mut Context<Self>) {
        let _ = self.db.delete_note_permanently(note_id);
        self.reload_data();
        cx.notify();
    }

    pub fn convert_note_to_task(
        &mut self,
        note_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(note) = self.notes.iter().find(|n| n.id == note_id).cloned() {
            let now = Utc::now().timestamp_millis();
            let title = if note.title.trim().is_empty() {
                note.content.lines().next().unwrap_or("Task").to_string()
            } else {
                note.title
            };
            let task = Task {
                id: 0,
                title,
                notes: note.content,
                tags: note.tags,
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
                created_at_millis: now,
                sort_order: 0,
                sync_id: String::new(),
                updated_at_millis: now,
                deleted_at_millis: None,
            };
            let _ = self.db.save_task(&task);
            self.reload_data();
            self.close_overlay(window, cx);
            self.select_tab(Tab::Tasks, cx);
        }
    }

    pub fn export_note_md(&mut self, note_id: i64, cx: &mut Context<Self>) {
        if let Some(note) = self.notes.iter().find(|n| n.id == note_id).cloned() {
            let default_name = format!(
                "{}.md",
                if note.title.trim().is_empty() {
                    "note"
                } else {
                    note.title.trim()
                }
            );
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(&default_name)
                .add_filter("Markdown", &["md"])
                .save_file()
            {
                let md = if note.title.trim().is_empty() {
                    note.content
                } else {
                    format!("# {}\n\n{}", note.title.trim(), note.content)
                };
                if std::fs::write(&path, md).is_ok() {
                    self.status_message = Some(format!("Exported to {}", path.display()));
                    cx.notify();
                }
            }
        }
    }

    // --- Prefs & Backup ---

    pub fn set_language(&mut self, lang: Language, cx: &mut Context<Self>) {
        self.prefs.language = lang;
        let _ = self.prefs.save();
        crate::tray::update_tray_language(lang, cx);
        cx.notify();
    }

    pub fn open_new_task_from_external(&mut self, cx: &mut Context<Self>) {
        self.active_tab = Tab::Tasks;
        self.context_menu = None;
        self.date_picker = None;
        self.task_draft = TaskDraft::default();
        self.overlay = Some(Overlay::TaskEditor);
        self.view_generation = self.view_generation.wrapping_add(1);
        cx.notify();
    }

    pub fn quick_add_task_title(&mut self, raw_title: &str, cx: &mut Context<Self>) {
        let title = raw_title.trim();
        if title.is_empty() {
            return;
        }
        let now = Utc::now().timestamp_millis();
        let task = Task {
            id: 0,
            title: title.to_string(),
            notes: String::new(),
            tags: String::new(),
            is_alarm: false,
            is_completed: false,
            priority: TaskPriority::None,
            due_date_epoch_day: None,
            due_time_minutes: None,
            duration_minutes: None,
            reminder_offsets_minutes: String::new(),
            estimated_pomodoros: None,
            completed_pomodoros: 0,
            recurrence_rule: TaskRecurrenceRule::None,
            created_at_millis: now,
            completed_at_millis: None,
            sort_order: 0,
            sync_id: String::new(),
            updated_at_millis: now,
            deleted_at_millis: None,
        };
        if self.db.save_task(&task).is_ok() {
            self.reload_data();
            cx.notify();
        }
    }

    pub fn snooze_task_minutes(&mut self, task_id: i64, minutes: i32, cx: &mut Context<Self>) {
        let Some(mut task) = self.tasks.iter().find(|t| t.id == task_id).cloned() else {
            return;
        };
        let today = today_epoch_day();
        let base_day = task.due_date_epoch_day.unwrap_or(today);
        let base_min = task
            .due_time_minutes
            .unwrap_or_else(|| current_minutes_of_day(Local::now()));
        let (next_day, next_min) = snooze_task_schedule(base_day, base_min, minutes);
        task.due_date_epoch_day = Some(next_day);
        task.due_time_minutes = Some(next_min);
        task.updated_at_millis = Utc::now().timestamp_millis();
        self.fired_reminders.retain(|&(id, _, _, _)| id != task_id);
        if self.db.save_task(&task).is_ok() {
            self.reload_data();
            cx.notify();
        }
    }

    pub fn complete_habit_from_notification(
        &mut self,
        habit_id: i64,
        epoch_day: i64,
        cx: &mut Context<Self>,
    ) {
        let Some(habit) = self.habits.iter().find(|h| h.id == habit_id) else {
            return;
        };
        let target = habit.daily_target_count.max(1);
        let current = self
            .habit_logs
            .iter()
            .find(|l| l.habit_id == habit_id && l.epoch_day == epoch_day)
            .map(|l| l.progress_count)
            .unwrap_or(0);
        if current < target
            && self
                .db
                .set_habit_progress(habit_id, epoch_day, target)
                .is_ok()
        {
            self.reload_data();
            cx.notify();
        }
    }

    /// Tray quick action: focus the Focus tab and start a 25-minute Pomodoro session.
    pub fn start_tray_pomodoro(&mut self, cx: &mut Context<Self>) {
        self.active_tab = Tab::Focus;
        self.overlay = None;
        self.context_menu = None;
        self.view_generation = self.view_generation.wrapping_add(1);
        crate::tray::start_pomodoro_25(&mut self.focus_engine, Utc::now().timestamp_millis());
        self._tick_task = spawn_tick_loop(cx);
        self.sync_tray_status(cx);
        cx.notify();
    }

    pub fn save_window_size(&mut self, width: f32, height: f32) {
        self.prefs.window_width = width;
        self.prefs.window_height = height;
        let (w, h) = self.prefs.clamped_window_size();
        self.prefs.window_width = w;
        self.prefs.window_height = h;
        let _ = self.prefs.save();
    }

    pub fn set_alert_mode(&mut self, mode: FocusAlertMode, cx: &mut Context<Self>) {
        self.prefs.focus_alert_mode = mode;
        let _ = self.prefs.save();
        cx.notify();
    }

    pub fn export_backup(&mut self, cx: &mut Context<Self>) {
        let s = strings(self.prefs.language);
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("tazk_backup.json")
            .add_filter("JSON", &["json"])
            .save_file()
        {
            if let Ok(snapshot) = self.db.export_snapshot() {
                if let Ok(json) = backup::to_json(&snapshot) {
                    if std::fs::write(&path, json).is_ok() {
                        self.status_message =
                            Some(format!("{} {}", s.status_exported, path.display()));
                    }
                }
            }
            cx.notify();
        }
    }

    pub fn import_backup(&mut self, cx: &mut Context<Self>) {
        let s = strings(self.prefs.language);
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        {
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Ok(snapshot) = backup::from_json(&raw) {
                    if self.db.import_snapshot(&snapshot).is_ok() {
                        self.reload_data();
                        self.status_message =
                            Some(format!("{} {}", s.status_imported, path.display()));
                    }
                }
            }
            cx.notify();
        }
    }

    pub fn pick_syncthing_folder(&mut self, cx: &mut Context<Self>) {
        let s = strings(self.prefs.language);
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.prefs.syncthing_dir = folder.display().to_string();
            let _ = self.prefs.save();
            self.status_message = Some(format!(
                "{}: {}",
                s.status_syncthing_folder,
                folder.display()
            ));
            cx.notify();
        }
    }

    pub fn run_syncthing_sync(&mut self, cx: &mut Context<Self>) {
        let s = strings(self.prefs.language);
        let dir = self.prefs.syncthing_dir.trim().to_string();
        if dir.is_empty() {
            self.status_message = Some(s.status_syncthing_pick_first.to_string());
            cx.notify();
            return;
        }
        let path = std::path::Path::new(&dir);
        if let Ok(local) = self.db.export_snapshot() {
            match crate::data::sync::sync_with_folder(path, &local) {
                Ok((merged, peers)) => {
                    if peers > 0 {
                        let _ = self.db.import_snapshot(&merged);
                        self.reload_data();
                    }
                    self.status_message = Some(format!(
                        "{} ({peers}) → {}",
                        s.status_synced,
                        crate::data::sync::LINUX_SYNC_FILE
                    ));
                }
                Err(err) => {
                    self.status_message = Some(format!("{}: {err}", s.status_sync_error));
                }
            }
        }
        cx.notify();
    }

    fn handle_global_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = ev.keystroke.key.as_str();
        let mods = ev.keystroke.modifiers;

        if key == "escape" && self.context_menu.is_some() {
            self.close_context_menu(cx);
            return;
        }
        if key == "escape" && self.date_picker.is_some() {
            self.date_picker = None;
            cx.notify();
            return;
        }
        if key == "escape" && self.overlay.is_some() {
            self.close_overlay(window, cx);
            return;
        }
        if mods.control {
            match key {
                "1" => self.select_tab(Tab::Tasks, cx),
                "2" => self.select_tab(Tab::Calendar, cx),
                "3" => self.select_tab(Tab::Focus, cx),
                "4" => self.select_tab(Tab::Habits, cx),
                "5" => self.select_tab(Tab::Notes, cx),
                "k" | "K" => self.open_overlay(Overlay::Search, window, cx),
                "," => self.open_overlay(Overlay::Settings, window, cx),
                "/" => self.open_overlay(Overlay::Shortcuts, window, cx),
                "n" | "N" if self.overlay.is_none() => match self.active_tab {
                    Tab::Habits => self.open_new_habit(window, cx),
                    Tab::Notes => self.open_new_note(window, cx),
                    Tab::Tasks | Tab::Calendar | Tab::Focus => self.open_new_task(window, cx),
                },
                "s" | "S" => match self.overlay {
                    Some(Overlay::NoteEditor) => self.save_note_draft(window, cx),
                    Some(Overlay::TaskEditor) => self.save_task_draft(window, cx),
                    Some(Overlay::HabitEditor) => self.save_habit_draft(window, cx),
                    Some(Overlay::SmartFilterEditor) => self.save_smart_filter_draft(window, cx),
                    _ => {}
                },
                _ => {}
            }
        }
    }
}

impl Render for TazkApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        WindowBlur::update(window, cx);
        let theme = *cx.theme();

        let main_view = match self.active_tab {
            Tab::Tasks => ui::tasks::render_tasks(self, window, cx).into_any_element(),
            Tab::Calendar => ui::calendar::render_calendar(self, window, cx).into_any_element(),
            Tab::Focus => ui::focus::render_focus(self, window, cx).into_any_element(),
            Tab::Habits => ui::habits::render_habits(self, window, cx).into_any_element(),
            Tab::Notes => ui::notes::render_notes(self, window, cx).into_any_element(),
        };

        // Deep dark outer chrome + floating rounded inset content panel
        let animated_main = div()
            .id("main-scroll")
            .flex_1()
            .min_h_0()
            .h_full()
            .overflow_y_scroll()
            .p(px(24.))
            .child(main_view)
            .rising(("tab-view", self.view_generation));

        let inset_panel = div()
            .flex_1()
            .h_full()
            .my(px(8.))
            .mr(px(8.))
            .rounded(px(14.))
            .bg(theme.header_bg)
            .border_1()
            .border_color(theme.sidebar_border)
            .overflow_hidden()
            .child(animated_main);

        let mut root = div()
            .id("tazk-root")
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                this.handle_global_key(ev, window, cx);
            }))
            .relative()
            .w_full()
            .h_full()
            .flex()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(ui::sidebar::render_sidebar(self, window, cx))
            .child(inset_panel);

        if let Some(overlay) = self.overlay.clone() {
            let overlay_el = match overlay {
                Overlay::TaskEditor => ui::tasks::render_task_editor(self, window, cx),
                Overlay::SmartFilterEditor => {
                    ui::tasks::render_smart_filter_editor(self, window, cx)
                }
                Overlay::HabitEditor => ui::habits::render_habit_editor(self, window, cx),
                Overlay::HabitsOverview => ui::habits::render_habits_overview(self, window, cx),
                Overlay::FocusTaskPicker => ui::focus::render_focus_task_picker(self, window, cx),
                Overlay::NoteEditor => ui::notes::render_note_editor(self, window, cx),
                Overlay::Search => ui::search::render_search_overlay(self, window, cx),
                Overlay::Stats => ui::stats::render_stats_overlay(self, window, cx),
                Overlay::Settings => ui::settings::render_settings_overlay(self, window, cx),
                Overlay::Shortcuts => ui::shortcuts::render_shortcuts_overlay(self, window, cx),
            };
            root = root.child(overlay_el);
        }

        if self.date_picker.is_some() {
            root = root
                .child(ui::components::date_time_picker::render_date_time_picker_modal(self, cx));
        }

        if let Some(menu) = self.context_menu.clone() {
            root = root.child(ui::context_menu::render_context_menu(
                self, &menu, window, cx,
            ));
        }

        if let Some(toast) = self.undo_toast.clone() {
            let theme = *cx.theme();
            let s = strings(self.prefs.language);
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(20.))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(theme.metrics.gap_md)
                            .px(px(14.))
                            .py(px(10.))
                            .rounded(theme.radius_lg)
                            .bg(theme.popover)
                            .border_1()
                            .border_color(theme.border)
                            .shadow_lg()
                            .child(
                                div()
                                    .text_size(theme.metrics.text_sm)
                                    .text_color(theme.foreground)
                                    .child(toast.message),
                            )
                            .child(ui::components::button::button(
                                "btn-undo-toast",
                                s.btn_undo,
                                ui::components::button::ButtonVariant::Primary,
                                cx,
                                cx.listener(|this, _, _, cx| {
                                    this.trigger_undo(cx);
                                }),
                            ))
                            .child(ui::components::button::button(
                                "btn-dismiss-toast",
                                "×",
                                ui::components::button::ButtonVariant::Ghost,
                                cx,
                                cx.listener(|this, _, _, cx| {
                                    this.undo_toast = None;
                                    cx.notify();
                                }),
                            )),
                    ),
            );
        }

        root
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoAction {
    Task(i64),
    Habit(i64),
    Note(i64),
}

#[derive(Debug, Clone)]
pub struct UndoToast {
    pub action: UndoAction,
    pub message: &'static str,
    pub expires_at: std::time::Instant,
}

pub(crate) fn current_minutes_of_day(now: chrono::DateTime<Local>) -> i32 {
    (now.hour() * 60 + now.minute()) as i32
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NotificationKind {
    Task(i64),
    Habit(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingNotification {
    pub kind: NotificationKind,
    pub summary: String,
    pub body: String,
}

pub(crate) fn snooze_task_schedule(day: i64, time_min: i32, add_minutes: i32) -> (i64, i32) {
    let raw = time_min + add_minutes;
    let day_shift = i64::from(raw.div_euclid(1440));
    (day + day_shift, raw.rem_euclid(1440))
}

/// Collects all due task and habit reminders with their entity IDs for native notification actions.
pub(crate) fn collect_pending_notifications(
    tasks: &[Task],
    habits: &[Habit],
    habit_logs: &[HabitLog],
    today_epoch_day: i64,
    now_minutes: i32,
    fired: &mut HashSet<ReminderKey>,
) -> Vec<PendingNotification> {
    let mut notifications = Vec::new();
    for (id, title, offset) in collect_due_reminders(tasks, today_epoch_day, now_minutes, fired) {
        notifications.push(PendingNotification {
            kind: NotificationKind::Task(id),
            summary: title,
            body: format!("{offset} min"),
        });
    }
    for (id, name) in
        collect_due_habit_reminders(habits, habit_logs, today_epoch_day, now_minutes, fired)
    {
        notifications.push(PendingNotification {
            kind: NotificationKind::Habit(id),
            summary: name,
            body: "Tazk".to_string(),
        });
    }
    notifications
}

/// Collects all due task and habit reminders as `(summary, body)` notifications.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn collect_due_notifications(
    tasks: &[Task],
    habits: &[Habit],
    habit_logs: &[HabitLog],
    today_epoch_day: i64,
    now_minutes: i32,
    fired: &mut HashSet<ReminderKey>,
) -> Vec<(String, String)> {
    collect_pending_notifications(
        tasks,
        habits,
        habit_logs,
        today_epoch_day,
        now_minutes,
        fired,
    )
    .into_iter()
    .map(|n| (n.summary, n.body))
    .collect()
}

fn spawn_action_notification(
    item: PendingNotification,
    sound_name: Option<&'static str>,
    open_label: &'static str,
    complete_label: &'static str,
    snooze_label: &'static str,
    mark_done_label: &'static str,
    action_tx: Option<async_channel::Sender<crate::tray::TrayAction>>,
) {
    std::thread::spawn(move || {
        let mut notification = notify_rust::Notification::new();
        notification
            .summary(&item.summary)
            .body(&item.body)
            .appname("Tazk");
        if let Some(sound) = sound_name {
            notification.sound_name(sound);
        }
        if action_tx.is_some() {
            notification.action("default", open_label);
            match item.kind {
                NotificationKind::Task(_) => {
                    notification.action("complete", complete_label);
                    notification.action("snooze_10", snooze_label);
                }
                NotificationKind::Habit(_) => {
                    notification.action("complete", mark_done_label);
                }
            }
        }
        if let Ok(handle) = notification.show() {
            if let Some(tx) = action_tx {
                let kind = item.kind;
                handle.wait_for_action(|action| match (action, kind) {
                    ("default", _) => {
                        let _ = tx.try_send(crate::tray::TrayAction::Open);
                    }
                    ("complete", NotificationKind::Task(id)) => {
                        let _ = tx.try_send(crate::tray::TrayAction::CompleteTask(id));
                    }
                    ("snooze_10", NotificationKind::Task(id)) => {
                        let _ = tx.try_send(crate::tray::TrayAction::SnoozeTask(id, 10));
                    }
                    ("complete", NotificationKind::Habit(id)) => {
                        let _ = tx.try_send(crate::tray::TrayAction::CompleteHabitToday(id));
                    }
                    _ => {}
                });
            }
        }
    });
}

fn spawn_tick_loop(cx: &mut Context<TazkApp>) -> GpuiTask<()> {
    cx.spawn(async move |this, cx| loop {
        let interval = this
            .read_with(cx, |app, _| app.next_tick_interval())
            .unwrap_or_else(|_| Duration::from_secs(15));
        cx.background_executor().timer(interval).await;
        let keep_going = this.update(cx, |app, cx| {
            app.on_tick(cx);
        });
        if keep_going.is_err() {
            break;
        }
    })
}

fn spawn_clickable_notification(
    summary: String,
    body: String,
    sound_name: Option<&'static str>,
    open_label: &'static str,
    action_tx: Option<async_channel::Sender<crate::tray::TrayAction>>,
) {
    std::thread::spawn(move || {
        let mut notification = notify_rust::Notification::new();
        notification.summary(&summary).body(&body).appname("Tazk");
        if let Some(sound) = sound_name {
            notification.sound_name(sound);
        }
        if action_tx.is_some() {
            notification.action("default", open_label);
        }
        if let Ok(handle) = notification.show() {
            if let Some(tx) = action_tx {
                handle.wait_for_action(|action| {
                    if action == "default" {
                        let _ = tx.try_send(crate::tray::TrayAction::Open);
                    }
                });
            }
        }
    });
}

fn play_focus_complete_sound() {
    std::thread::spawn(|| {
        let canberra = std::process::Command::new("canberra-gtk-play")
            .args(["-i", "complete"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if matches!(canberra, Ok(status) if status.success()) {
            return;
        }
        let _ = std::process::Command::new("paplay")
            .arg("/usr/share/sounds/freedesktop/stereo/complete.oga")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    });
}

/// Opens the main Tazk window bound to the existing app entity.
pub fn open_main_window(cx: &mut gpui::App, app: gpui::Entity<TazkApp>) {
    let background = cx.theme().window_background();
    let (win_w, win_h) = app.read(cx).prefs.clamped_window_size();
    let bounds = gpui::Bounds::centered(None, gpui::size(gpui::px(win_w), gpui::px(win_h)), cx);
    cx.open_window(
        gpui::WindowOptions {
            app_id: Some("tazk".into()),
            window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
            window_min_size: Some(gpui::size(
                gpui::px(crate::data::prefs::MIN_WINDOW_WIDTH),
                gpui::px(crate::data::prefs::MIN_WINDOW_HEIGHT),
            )),
            window_background: background,
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("Tazk".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            ..Default::default()
        },
        move |window, cx| {
            WindowBlur::update(window, cx);
            app.update(cx, |app, cx| app.attach_window(window, cx));
            app
        },
    )
    .detach();
}

fn parse_numbered_prefix(line: &str) -> Option<(usize, &str)> {
    let dot = line.find(". ")?;
    let digits = &line[..dot];
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let num = digits.parse::<usize>().ok()?;
    Some((num, &line[dot + 2..]))
}

fn strip_block_prefix(line: &str) -> &str {
    if let Some(rest) = line
        .strip_prefix("### ")
        .or_else(|| line.strip_prefix("## "))
        .or_else(|| line.strip_prefix("# "))
        .or_else(|| line.strip_prefix("- [ ] "))
        .or_else(|| line.strip_prefix("- [x] "))
        .or_else(|| line.strip_prefix("- [X] "))
        .or_else(|| line.strip_prefix("- "))
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| line.strip_prefix("> "))
    {
        return rest;
    }
    if let Some((_, rest)) = parse_numbered_prefix(line) {
        return rest;
    }
    line
}
