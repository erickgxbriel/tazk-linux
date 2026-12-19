use chrono::Utc;
use gpui::prelude::*;
use gpui::{div, px, rgba, Context, FontWeight, Window};

use crate::app::{Overlay, TazkApp};
use crate::domain::focus_engine::FocusPhase;
use crate::i18n::strings;
use crate::icons::icon;
use crate::model::FocusMode;
use crate::theme::ActiveTheme as _;
use crate::ui::components::button::{button, ButtonVariant};
use crate::ui::components::modal::modal_overlay;
use crate::ui::focus_orb::render_focus_orb;
use crate::ui::motion::{Pressing as _, PRESS_SCALE};

type ClickHandler = Box<dyn Fn(&mut TazkApp, &mut Context<TazkApp>)>;

pub fn render_focus(
    app: &TazkApp,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> impl IntoElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let eng = &app.focus_engine;

    let display_sec = eng.display_seconds();
    let mins = display_sec / 60;
    let secs = display_sec % 60;
    let time_text = format!("{mins:02}:{secs:02}");

    let is_break = matches!(
        eng.phase,
        FocusPhase::BreakRunning | FocusPhase::BreakPaused | FocusPhase::BreakCompleted
    );
    let is_running = eng.is_ticking();
    let phase_label = match eng.phase {
        FocusPhase::Idle => s.focus_ready,
        FocusPhase::FocusRunning => s.focus_running,
        FocusPhase::FocusPaused | FocusPhase::BreakPaused => s.focus_paused,
        FocusPhase::BreakRunning => s.focus_break,
        FocusPhase::FocusCompleted => s.focus_done_title,
        FocusPhase::BreakCompleted => s.break_done_title,
    };

    // Quick daily focus stats
    let now_ms = Utc::now().timestamp_millis();
    let day_ms: i64 = 86_400_000;
    let today_min: i32 = app
        .focus_sessions
        .iter()
        .filter(|f| now_ms - f.ended_at_millis < day_ms)
        .map(|f| f.net_focus_seconds / 60)
        .sum();
    let week_min: i32 = app
        .focus_sessions
        .iter()
        .filter(|f| now_ms - f.ended_at_millis < day_ms * 7)
        .map(|f| f.net_focus_seconds / 60)
        .sum();
    let total_sessions = app.focus_sessions.len();

    let seg_btn = |id: &'static str,
                   label: &'static str,
                   active: bool,
                   window: &mut Window,
                   cx: &mut Context<TazkApp>,
                   on_click: ClickHandler| {
        div()
            .id(id)
            .px(px(14.))
            .h(px(30.))
            .rounded(px(999.))
            .flex()
            .items_center()
            .justify_center()
            .bg(if active {
                gpui::rgb(0xfafafa).into()
            } else {
                gpui::transparent_black()
            })
            .text_color(if active {
                gpui::rgb(0x111111)
            } else {
                gpui::rgb(0x9a9aa0)
            })
            .text_size(px(12.5))
            .font_weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .cursor_pointer()
            .hover(move |st| {
                if active {
                    st
                } else {
                    st.text_color(gpui::rgb(0xfafafa))
                }
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                on_click(this, cx);
            }))
            .pressing(id, PRESS_SCALE, window, cx)
            .child(label)
    };

    let mode_capsule = div()
        .flex()
        .items_center()
        .p(px(3.))
        .rounded(px(999.))
        .bg(rgba(0xffffff0a))
        .border_1()
        .border_color(rgba(0xffffff12))
        .child(seg_btn(
            "mode-pomo",
            s.focus_pomodoro,
            eng.mode == FocusMode::Pomodoro,
            window,
            cx,
            Box::new(|this, cx| this.focus_set_mode(FocusMode::Pomodoro, cx)),
        ))
        .child(seg_btn(
            "mode-sw",
            s.focus_stopwatch,
            eng.mode == FocusMode::Stopwatch,
            window,
            cx,
            Box::new(|this, cx| this.focus_set_mode(FocusMode::Stopwatch, cx)),
        ));

    let presets_capsule = div()
        .flex()
        .items_center()
        .p(px(3.))
        .rounded(px(999.))
        .bg(rgba(0xffffff08))
        .border_1()
        .border_color(rgba(0xffffff10))
        .child(seg_btn(
            "preset-15",
            "15 / 3",
            eng.focus_duration_minutes == 15,
            window,
            cx,
            Box::new(|this, cx| this.focus_select_preset(15, 3, cx)),
        ))
        .child(seg_btn(
            "preset-25",
            "25 / 5",
            eng.focus_duration_minutes == 25,
            window,
            cx,
            Box::new(|this, cx| this.focus_select_preset(25, 5, cx)),
        ))
        .child(seg_btn(
            "preset-50",
            "50 / 10",
            eng.focus_duration_minutes == 50,
            window,
            cx,
            Box::new(|this, cx| this.focus_select_preset(50, 10, cx)),
        ));

    let linked_text = eng
        .linked_task_title
        .clone()
        .unwrap_or_else(|| s.focus_linked_none.to_string());

    let primary_cta = |id: &'static str,
                       label: &'static str,
                       icon_path: &'static str,
                       window: &mut Window,
                       cx: &mut Context<TazkApp>,
                       on_click: ClickHandler| {
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(9.))
            .h(px(46.))
            .px(px(28.))
            .rounded(px(999.))
            .bg(theme.primary)
            .text_color(theme.primary_foreground)
            .text_size(px(14.5))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(move |st| st.bg(theme.primary_hover))
            .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
            .pressing(id, PRESS_SCALE, window, cx)
            .child(icon(icon_path, px(16.), theme.primary_foreground))
            .child(label)
    };

    let controls = match eng.phase {
        FocusPhase::FocusCompleted => div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(primary_cta(
                "focus-start-break",
                s.focus_start_break,
                "icons/play.svg",
                window,
                cx,
                Box::new(|this, cx| {
                    this.focus_engine.start_break_from_alert();
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .id("focus-dismiss")
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(46.))
                    .px(px(20.))
                    .rounded(px(999.))
                    .bg(rgba(0xffffff0f))
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .text_size(px(13.5))
                    .text_color(theme.foreground)
                    .cursor_pointer()
                    .hover(move |st| st.bg(rgba(0xffffff1a)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.focus_engine.dismiss_completion_to_idle();
                        cx.notify();
                    }))
                    .pressing("focus-dismiss", PRESS_SCALE, window, cx)
                    .child(s.focus_dismiss),
            ),
        FocusPhase::BreakCompleted => div().flex().items_center().gap(px(10.)).child(primary_cta(
            "focus-start-next",
            s.focus_start_next,
            "icons/play.svg",
            window,
            cx,
            Box::new(|this, cx| {
                this.focus_engine
                    .start_next_pomodoro_from_alert(Utc::now().timestamp_millis());
                cx.notify();
            }),
        )),
        _ => {
            let mut row = div().flex().items_center().gap(px(12.)).child(primary_cta(
                "focus-play-pause",
                if is_running {
                    s.focus_btn_pause
                } else {
                    s.focus_btn_start
                },
                if is_running {
                    "icons/pause.svg"
                } else {
                    "icons/play.svg"
                },
                window,
                cx,
                Box::new(|this, cx| this.focus_toggle_play(cx)),
            ));
            if eng.phase != FocusPhase::Idle {
                row = row.child(
                    div()
                        .id("focus-stop")
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(46.))
                        .h(px(46.))
                        .rounded(px(999.))
                        .bg(rgba(0xffffff0f))
                        .border_1()
                        .border_color(rgba(0xffffff1a))
                        .cursor_pointer()
                        .hover(move |st| st.bg(theme.danger.opacity(0.65)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.focus_stop_and_save(cx);
                        }))
                        .pressing("focus-stop", PRESS_SCALE, window, cx)
                        .child(icon("icons/stop.svg", px(17.), theme.foreground)),
                );
            }
            row
        }
    };

    let stat_chip = |label: &'static str, value: String| {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.))
            .py(px(12.))
            .rounded(px(14.))
            .bg(rgba(0xffffff06))
            .border_1()
            .border_color(rgba(0xffffff0f))
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.foreground)
                    .child(value),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(label),
            )
    };

    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(20.))
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .child(
                    div()
                        .text_size(px(24.))
                        .font_weight(FontWeight::BOLD)
                        .child(s.tab_focus),
                )
                .child(mode_capsule),
        )
        .child(
            div()
                .w(px(500.))
                .max_w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(22.))
                .py(px(30.))
                .px(px(28.))
                .rounded(px(22.))
                .bg(gpui::rgb(0x111113))
                .border_1()
                .border_color(rgba(0xffffff12))
                .when(eng.mode == FocusMode::Pomodoro, |this| {
                    this.child(presets_capsule)
                })
                .child(render_focus_orb(
                    eng.progress_fraction(),
                    is_break,
                    is_running,
                    time_text,
                    phase_label,
                    theme.foreground,
                    theme.muted_foreground,
                    theme.status_success,
                ))
                .child(
                    div()
                        .id("focus-task-picker-btn")
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .px(px(14.))
                        .py(px(6.))
                        .rounded(px(999.))
                        .bg(rgba(0xffffff08))
                        .border_1()
                        .border_color(rgba(0xffffff12))
                        .cursor_pointer()
                        .hover(move |st| st.bg(rgba(0xffffff12)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_overlay(Overlay::FocusTaskPicker, window, cx);
                        }))
                        .pressing("focus-task-picker-btn", PRESS_SCALE, window, cx)
                        .child(icon(
                            "icons/circle-check.svg",
                            px(13.),
                            theme.muted_foreground,
                        ))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(if eng.linked_task_title.is_some() {
                                    theme.foreground
                                } else {
                                    theme.muted_foreground
                                })
                                .child(linked_text),
                        ),
                )
                .child(controls),
        )
        .child(
            div()
                .w(px(500.))
                .max_w_full()
                .flex()
                .gap(px(10.))
                .child(stat_chip(s.focus_today, format!("{today_min}m")))
                .child(stat_chip(s.focus_week, format!("{week_min}m")))
                .child(stat_chip(s.focus_sessions, total_sessions.to_string())),
        )
}

pub fn render_focus_task_picker(
    app: &TazkApp,
    _window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> gpui::AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let current_id = app.focus_engine.linked_task_id;
    let open_tasks: Vec<_> = app
        .tasks
        .iter()
        .filter(|t| !t.is_completed)
        .cloned()
        .collect();

    let mut rows = div().flex().flex_col().gap(px(4.)).child(
        div()
            .id("ftp-none")
            .flex()
            .items_center()
            .justify_between()
            .p(px(10.))
            .rounded(theme.radius)
            .bg(if current_id.is_none() {
                theme.sidebar_accent
            } else {
                theme.secondary
            })
            .cursor_pointer()
            .hover(move |st| st.bg(theme.secondary_hover))
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_engine.link_task(None, None);
                this.close_overlay(window, cx);
            }))
            .child(
                div()
                    .text_size(theme.metrics.text_sm)
                    .text_color(theme.muted_foreground)
                    .child(s.focus_linked_none),
            ),
    );

    for t in open_tasks {
        let tid = t.id;
        let title = t.title.clone();
        let selected = current_id == Some(tid);
        rows = rows.child(
            div()
                .id(("ftp-task", tid as usize))
                .flex()
                .items_center()
                .justify_between()
                .p(px(10.))
                .rounded(theme.radius)
                .bg(if selected {
                    theme.sidebar_accent
                } else {
                    theme.secondary
                })
                .cursor_pointer()
                .hover(move |st| st.bg(theme.secondary_hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus_engine.link_task(Some(tid), Some(title.clone()));
                    this.close_overlay(window, cx);
                }))
                .child(div().text_size(theme.metrics.text_sm).child(t.title))
                .when(selected, |this| {
                    this.child(icon("icons/check.svg", px(14.), theme.status_success))
                }),
        );
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_md)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme.metrics.text_lg)
                        .font_weight(FontWeight::BOLD)
                        .child(s.focus_pick_task),
                )
                .child(button(
                    "ftp-close",
                    s.btn_close,
                    ButtonVariant::Ghost,
                    cx,
                    cx.listener(|this, _, window, cx| {
                        this.close_overlay(window, cx);
                    }),
                )),
        )
        .child(rows);

    modal_overlay(
        "focus-task-picker",
        px(460.),
        cx,
        cx.listener(|this, _, window, cx| {
            this.close_overlay(window, cx);
        }),
        body,
    )
}
