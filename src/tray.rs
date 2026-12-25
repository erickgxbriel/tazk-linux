use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;

use gpui::{AnyWindowHandle, App, Entity, Global, Window};
use ksni::blocking::Handle as KsniHandle;
use ksni::blocking::TrayMethods as _;
use ksni::menu::StandardItem;
use ksni::{Category, Icon, MenuItem, Status, Tray};

use crate::app::TazkApp;
use crate::data::prefs::Language;
use crate::domain::focus_engine::{FocusPhase, FocusTimerEngine};
use crate::i18n::strings;
use crate::model::FocusMode;

/// User-facing actions exposed by the StatusNotifierItem menu, CLI IPC, and notifications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    Open,
    NewTask,
    AddTask(String),
    ToggleFocusPause,
    StartPomodoro,
    CompleteTask(i64),
    SnoozeTask(i64, i32),
    CompleteHabitToday(i64),
    Quit,
}

/// High-level routing decision for a tray action, kept pure so it can be tested headlessly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayRoute {
    ShowWindow,
    ShowWindowAndNewTask,
    AddTaskSilently(String),
    ToggleFocusPause,
    ShowWindowAndStartPomodoro25,
    CompleteTask(i64),
    SnoozeTask(i64, i32),
    CompleteHabitToday(i64),
    Quit,
}

pub fn route_tray_action(action: TrayAction) -> TrayRoute {
    match action {
        TrayAction::Open => TrayRoute::ShowWindow,
        TrayAction::NewTask => TrayRoute::ShowWindowAndNewTask,
        TrayAction::AddTask(title) => TrayRoute::AddTaskSilently(title),
        TrayAction::ToggleFocusPause => TrayRoute::ToggleFocusPause,
        TrayAction::StartPomodoro => TrayRoute::ShowWindowAndStartPomodoro25,
        TrayAction::CompleteTask(id) => TrayRoute::CompleteTask(id),
        TrayAction::SnoozeTask(id, mins) => TrayRoute::SnoozeTask(id, mins),
        TrayAction::CompleteHabitToday(id) => TrayRoute::CompleteHabitToday(id),
        TrayAction::Quit => TrayRoute::Quit,
    }
}

/// Dynamic focus status mirrored into the StatusNotifierItem tooltip and menu.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrayStatus {
    pub focus_label: Option<String>,
    pub focus_can_pause: bool,
    pub focus_is_running: bool,
}

pub fn build_tray_status(engine: &FocusTimerEngine, language: Language) -> TrayStatus {
    let s = strings(language);
    let secs = if engine.mode == FocusMode::Pomodoro {
        engine.remaining_seconds.max(0)
    } else {
        engine.elapsed_focus_seconds.max(0)
    };
    let time = format!("{:02}:{:02}", secs / 60, secs % 60);
    match engine.phase {
        FocusPhase::FocusRunning => TrayStatus {
            focus_label: Some(format!("{} · {time}", s.focus_running)),
            focus_can_pause: true,
            focus_is_running: true,
        },
        FocusPhase::BreakRunning => TrayStatus {
            focus_label: Some(format!("{} · {time}", s.focus_break)),
            focus_can_pause: true,
            focus_is_running: true,
        },
        FocusPhase::FocusPaused | FocusPhase::BreakPaused => TrayStatus {
            focus_label: Some(format!("{} · {time}", s.focus_paused)),
            focus_can_pause: true,
            focus_is_running: false,
        },
        FocusPhase::Idle | FocusPhase::FocusCompleted | FocusPhase::BreakCompleted => {
            TrayStatus::default()
        }
    }
}

/// Starts a fresh 25-minute Pomodoro focus session (or resumes an idle/completed engine).
pub fn start_pomodoro_25(engine: &mut FocusTimerEngine, now_millis: i64) {
    if engine.phase != FocusPhase::Idle {
        engine.reset_to_idle();
    }
    engine.set_mode(FocusMode::Pomodoro);
    engine.select_preset(25, 5);
    engine.start_or_resume(now_millis);
}

static CLOSE_TO_TRAY: AtomicBool = AtomicBool::new(false);

pub fn set_close_to_tray(enabled: bool) {
    CLOSE_TO_TRAY.store(enabled, Ordering::SeqCst);
}

pub fn close_to_tray_enabled() -> bool {
    CLOSE_TO_TRAY.load(Ordering::SeqCst)
}

/// Global runtime bridge between the background tray service and the GPUI app.
pub struct TrayRuntime {
    pub tray: TrayHandle,
    pub action_tx: async_channel::Sender<TrayAction>,
    pub app: Entity<TazkApp>,
    pub window: Option<AnyWindowHandle>,
}

impl Global for TrayRuntime {}

pub struct TazkTray {
    tx: async_channel::Sender<TrayAction>,
    language: Language,
    status: TrayStatus,
}

impl Tray for TazkTray {
    fn id(&self) -> String {
        "tazk".to_string()
    }

    fn category(&self) -> Category {
        Category::ApplicationStatus
    }

    fn status(&self) -> Status {
        Status::Active
    }

    fn title(&self) -> String {
        match &self.status.focus_label {
            Some(label) => format!("Tazk · {label}"),
            None => "Tazk".to_string(),
        }
    }

    fn icon_name(&self) -> String {
        // Leave empty so KDE Plasma renders `icon_pixmap` instead of looking up
        // a missing "tazk" icon in the active system theme.
        String::new()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        tray_icon().into_iter().collect()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.try_send(TrayAction::Open);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let s = strings(self.language);
        let mut items = vec![
            menu_item(s.tray_open, TrayAction::Open),
            menu_item(s.tray_new_task, TrayAction::NewTask),
            MenuItem::Separator,
        ];
        if self.status.focus_can_pause {
            if let Some(label) = &self.status.focus_label {
                items.push(MenuItem::Standard(StandardItem {
                    label: label.clone(),
                    enabled: false,
                    ..Default::default()
                }));
            }
            let toggle_label = if self.status.focus_is_running {
                s.tray_pause
            } else {
                s.tray_resume
            };
            items.push(menu_item(toggle_label, TrayAction::ToggleFocusPause));
        }
        items.push(menu_item(s.tray_pomodoro, TrayAction::StartPomodoro));
        items.push(MenuItem::Separator);
        items.push(menu_item(s.tray_quit, TrayAction::Quit));
        items
    }
}

fn menu_item(label: &'static str, action: TrayAction) -> MenuItem<TazkTray> {
    MenuItem::Standard(StandardItem {
        label: label.to_string(),
        activate: Box::new(move |tray| {
            let _ = tray.tx.try_send(action.clone());
        }),
        ..Default::default()
    })
}

static TRAY_ICON: LazyLock<Option<Icon>> =
    LazyLock::new(|| decode_icon(include_bytes!("../assets/tazk-icon-64.png")));

fn tray_icon() -> Option<Icon> {
    TRAY_ICON.clone()
}

fn decode_icon(png_bytes: &[u8]) -> Option<Icon> {
    let decoder = png::Decoder::new(Cursor::new(png_bytes));
    let mut reader = decoder.read_info().ok()?;
    let size = reader.output_buffer_size()?;
    let mut buffer = vec![0; size];
    let info = reader.next_frame(&mut buffer).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let mut data = buffer[..info.buffer_size()].to_vec();
    for pixel in data.as_chunks_mut::<4>().0 {
        // ksni expects ARGB32; the PNG decodes to RGBA8.
        pixel.rotate_right(1);
    }
    Some(Icon {
        width: info.width as i32,
        height: info.height as i32,
        data,
    })
}

#[derive(Clone)]
pub struct TrayHandle {
    handle: Option<KsniHandle<TazkTray>>,
}

impl TrayHandle {
    /// Updates the menu language without blocking the GPUI render thread.
    pub fn set_language(&self, language: Language) {
        let Some(handle) = self.handle.clone() else {
            return;
        };
        std::thread::spawn(move || {
            let _ = handle.update(move |tray| {
                tray.language = language;
            });
        });
    }

    /// Updates the dynamic focus status without blocking the GPUI render thread.
    pub fn set_status(&self, status: TrayStatus) {
        let Some(handle) = self.handle.clone() else {
            return;
        };
        std::thread::spawn(move || {
            let _ = handle.update(move |tray| {
                tray.status = status;
            });
        });
    }

    pub fn shutdown(&self) {
        if let Some(handle) = &self.handle {
            let _ = handle.shutdown();
        }
    }
}

/// Spawns the StatusNotifierItem service on its own thread/runtime.
/// Falls back gracefully (no tray, no panic) when D-Bus or the watcher is unavailable.
pub fn spawn_tray(language: Language, tx: async_channel::Sender<TrayAction>) -> TrayHandle {
    let tray = TazkTray {
        tx,
        language,
        status: TrayStatus::default(),
    };
    let handle = match tray.assume_sni_available(true).spawn() {
        Ok(handle) => Some(handle),
        Err(err) => {
            eprintln!("tazk: system tray unavailable ({err}); continuing without tray");
            None
        }
    };
    TrayHandle { handle }
}

pub fn action_sender(cx: &App) -> Option<async_channel::Sender<TrayAction>> {
    cx.try_global::<TrayRuntime>().map(|r| r.action_tx.clone())
}

/// Registers close-to-tray interception and tracks the live window handle for reopening.
pub fn register_window(window: &mut Window, cx: &mut App) {
    let handle = window.window_handle();
    if cx.has_global::<TrayRuntime>() {
        cx.global_mut::<TrayRuntime>().window = Some(handle);
    }
    window.on_window_should_close(&*cx, |window, cx| {
        let size = window.viewport_size();
        let w = f32::from(size.width);
        let h = f32::from(size.height);
        if let Some(app) = cx.try_global::<TrayRuntime>().map(|r| r.app.clone()) {
            app.update(cx, |app, _| {
                app.save_window_size(w, h);
            });
        }
        // Always return `true` so Wayland destroys the window asynchronously via
        // `callbacks.close` instead of synchronously inside `xdg_toplevel::Event::Close`.
        // Keeping the process alive when `close_to_tray` is true is handled by
        // `QuitMode::Explicit` and `on_window_closed`.
        true
    });
}

/// Ensures the main window exists and is activated. Returns `true` if it had to be reopened.
pub fn ensure_main_window(cx: &mut App) -> bool {
    let (app, current_window) = {
        let Some(runtime) = cx.try_global::<TrayRuntime>() else {
            return false;
        };
        (runtime.app.clone(), runtime.window)
    };
    if let Some(handle) = current_window {
        if handle
            .update(cx, |_, window, _| {
                window.activate_window();
            })
            .is_ok()
        {
            return false;
        }
    }
    crate::app::open_main_window(cx, app);
    true
}

pub fn update_tray_language(language: Language, cx: &App) {
    if let Some(runtime) = cx.try_global::<TrayRuntime>() {
        runtime.tray.set_language(language);
    }
}

pub fn update_tray_status(status: TrayStatus, cx: &App) {
    if let Some(runtime) = cx.try_global::<TrayRuntime>() {
        runtime.tray.set_status(status);
    }
}

pub fn dispatch_tray_action(action: TrayAction, cx: &mut App) {
    match route_tray_action(action) {
        TrayRoute::ShowWindow => {
            ensure_main_window(cx);
        }
        TrayRoute::ShowWindowAndNewTask => {
            ensure_main_window(cx);
            if let Some(app) = cx.try_global::<TrayRuntime>().map(|r| r.app.clone()) {
                app.update(cx, |app, cx| app.open_new_task_from_external(cx));
            }
        }
        TrayRoute::AddTaskSilently(title) => {
            if let Some(app) = cx.try_global::<TrayRuntime>().map(|r| r.app.clone()) {
                app.update(cx, |app, cx| app.quick_add_task_title(&title, cx));
            }
        }
        TrayRoute::ToggleFocusPause => {
            if let Some(app) = cx.try_global::<TrayRuntime>().map(|r| r.app.clone()) {
                app.update(cx, |app, cx| app.focus_toggle_play(cx));
            }
        }
        TrayRoute::ShowWindowAndStartPomodoro25 => {
            ensure_main_window(cx);
            if let Some(app) = cx.try_global::<TrayRuntime>().map(|r| r.app.clone()) {
                app.update(cx, |app, cx| app.start_tray_pomodoro(cx));
            }
        }
        TrayRoute::CompleteTask(task_id) => {
            if let Some(app) = cx.try_global::<TrayRuntime>().map(|r| r.app.clone()) {
                app.update(cx, |app, cx| app.toggle_task_completed(task_id, true, cx));
            }
        }
        TrayRoute::SnoozeTask(task_id, minutes) => {
            if let Some(app) = cx.try_global::<TrayRuntime>().map(|r| r.app.clone()) {
                app.update(cx, |app, cx| app.snooze_task_minutes(task_id, minutes, cx));
            }
        }
        TrayRoute::CompleteHabitToday(habit_id) => {
            if let Some(app) = cx.try_global::<TrayRuntime>().map(|r| r.app.clone()) {
                let today = crate::domain::recurrence::today_epoch_day();
                app.update(cx, |app, cx| {
                    app.complete_habit_from_notification(habit_id, today, cx)
                });
            }
        }
        TrayRoute::Quit => {
            if let Some(runtime) = cx.try_global::<TrayRuntime>() {
                runtime.tray.shutdown();
            }
            cx.quit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::prefs::Language;
    use crate::domain::focus_engine::FocusPhase;
    use crate::model::FocusMode;

    #[test]
    fn tray_menu_labels_follow_active_language() {
        let (tx, _rx) = async_channel::unbounded();
        for (lang, expected) in [
            (
                Language::PtBr,
                ["Abrir", "Nova tarefa", "Pomodoro 25m", "Sair"],
            ),
            (Language::En, ["Open", "New task", "Pomodoro 25m", "Quit"]),
            (
                Language::Es,
                ["Abrir", "Nueva tarea", "Pomodoro 25m", "Salir"],
            ),
        ] {
            let tray = TazkTray {
                tx: tx.clone(),
                language: lang,
                status: TrayStatus::default(),
            };
            let labels: Vec<String> = tray
                .menu()
                .into_iter()
                .filter_map(|item| match item {
                    MenuItem::Standard(item) => Some(item.label),
                    _ => None,
                })
                .collect();
            assert_eq!(labels, expected, "menu labels for {lang:?}");
        }
    }

    #[test]
    fn tray_icon_name_is_empty_so_plasma_uses_pixmap() {
        let (tx, _rx) = async_channel::unbounded();
        let tray = TazkTray {
            tx,
            language: Language::PtBr,
            status: TrayStatus::default(),
        };
        assert_eq!(tray.icon_name(), "");
        let pixmaps = tray.icon_pixmap();
        assert_eq!(pixmaps.len(), 1);
        assert_eq!(pixmaps[0].width, 64);
        assert_eq!(pixmaps[0].height, 64);
        assert_eq!(pixmaps[0].data.len(), 64 * 64 * 4);
    }

    #[test]
    fn tray_icon_fallback_decodes_embedded_png_as_argb() {
        let icon = tray_icon().expect("embedded PNG should decode");
        assert_eq!(icon.width, 64);
        assert_eq!(icon.height, 64);
        assert_eq!(icon.data.len(), 64 * 64 * 4);
    }

    #[test]
    fn tray_action_routing_matches_spec() {
        assert_eq!(route_tray_action(TrayAction::Open), TrayRoute::ShowWindow);
        assert_eq!(
            route_tray_action(TrayAction::NewTask),
            TrayRoute::ShowWindowAndNewTask
        );
        assert_eq!(
            route_tray_action(TrayAction::ToggleFocusPause),
            TrayRoute::ToggleFocusPause
        );
        assert_eq!(
            route_tray_action(TrayAction::StartPomodoro),
            TrayRoute::ShowWindowAndStartPomodoro25
        );
        assert_eq!(route_tray_action(TrayAction::Quit), TrayRoute::Quit);
    }

    #[test]
    fn build_tray_status_reflects_focus_phase() {
        let mut engine = FocusTimerEngine::default();
        assert_eq!(
            build_tray_status(&engine, Language::En),
            TrayStatus::default()
        );

        start_pomodoro_25(&mut engine, 0);
        let running = build_tray_status(&engine, Language::En);
        assert!(running.focus_can_pause);
        assert!(running.focus_is_running);
        assert!(running.focus_label.unwrap().contains("25:00"));

        engine.toggle_play_pause(1_000);
        let paused = build_tray_status(&engine, Language::En);
        assert!(paused.focus_can_pause);
        assert!(!paused.focus_is_running);
    }

    #[test]
    fn tray_pomodoro_action_starts_25_minute_session() {
        let mut engine = FocusTimerEngine::default();
        engine.set_mode(FocusMode::Stopwatch);
        start_pomodoro_25(&mut engine, 42_000);
        assert_eq!(engine.mode, FocusMode::Pomodoro);
        assert_eq!(engine.phase, FocusPhase::FocusRunning);
        assert_eq!(engine.focus_duration_minutes, 25);
        assert_eq!(engine.break_duration_minutes, 5);
        assert_eq!(engine.remaining_seconds, 25 * 60);
        assert_eq!(engine.started_at_millis, 42_000);
    }

    #[test]
    fn close_to_tray_flag_roundtrips() {
        let previous = close_to_tray_enabled();
        set_close_to_tray(true);
        assert!(close_to_tray_enabled());
        set_close_to_tray(false);
        assert!(!close_to_tray_enabled());
        set_close_to_tray(previous);
    }
}
