use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Window, div, px};

use crate::app::{ContextMenuState, ContextTarget, TazkApp};
use crate::domain::recurrence::today_epoch_day;
use crate::i18n::strings;
use crate::icons::icon;
use crate::theme::ActiveTheme as _;
use crate::ui::glass::{Glass as _, blurring, popover_fill};

fn menu_item(
    id: &'static str,
    svg_path: &'static str,
    label: impl Into<gpui::SharedString>,
    danger: bool,
    cx: &App,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let theme = *cx.theme();
    let fg = if danger {
        theme.status_error
    } else {
        theme.foreground
    };
    let hover_bg = if danger {
        theme.danger.opacity(0.45)
    } else {
        gpui::rgba(0xffffff16).into()
    };

    div()
        .id(id)
        .w_full()
        .flex()
        .items_center()
        .gap(px(9.))
        .px(px(10.))
        .py(px(7.))
        .rounded(px(8.))
        .text_size(theme.metrics.text_sm)
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .cursor_pointer()
        .hover(move |st| st.bg(hover_bg))
        .on_click(on_click)
        .child(icon(svg_path, px(14.), fg.opacity(0.9)))
        .child(label.into())
}

use gpui::App;

pub fn render_context_menu(
    app: &TazkApp,
    menu: &ContextMenuState,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);

    let vp = window.viewport_size();
    let menu_w = 216.0_f32;
    let est_h = 190.0_f32;
    let raw_x = menu.position.x.to_f64() as f32;
    let raw_y = menu.position.y.to_f64() as f32;
    let max_x = (vp.width.to_f64() as f32 - menu_w - 12.0).max(8.0);
    let max_y = (vp.height.to_f64() as f32 - est_h - 12.0).max(8.0);
    let left_px = px(raw_x.clamp(8.0, max_x));
    let top_px = px(raw_y.clamp(8.0, max_y));

    let sep = || {
        div()
            .w_full()
            .h(px(1.))
            .my(px(3.))
            .bg(gpui::rgba(0xffffff14))
    };

    let mut items = div().flex().flex_col().gap(px(2.));

    match menu.target {
        ContextTarget::Task(task_id) => {
            let is_completed = app
                .tasks
                .iter()
                .find(|t| t.id == task_id)
                .map(|t| t.is_completed)
                .unwrap_or(false);
            let done_label = if is_completed {
                s.filter_inbox
            } else {
                s.filter_completed
            };

            items = items
                .child(menu_item(
                    "ctx-task-edit",
                    "icons/file-text.svg",
                    s.notes_edit,
                    false,
                    cx,
                    cx.listener(move |this, _, window, cx| {
                        this.close_context_menu(cx);
                        this.open_edit_task(task_id, window, cx);
                    }),
                ))
                .child(menu_item(
                    "ctx-task-toggle",
                    "icons/circle-check.svg",
                    done_label,
                    false,
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        this.close_context_menu(cx);
                        this.toggle_task_completed(task_id, !is_completed, cx);
                    }),
                ))
                .child(menu_item(
                    "ctx-task-focus",
                    "icons/clock.svg",
                    s.tab_focus,
                    false,
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        this.close_context_menu(cx);
                        this.start_focus_from_task(task_id, cx);
                    }),
                ))
                .child(sep())
                .child(menu_item(
                    "ctx-task-del",
                    "icons/trash-2.svg",
                    s.btn_delete,
                    true,
                    cx,
                    cx.listener(move |this, _, window, cx| {
                        this.close_context_menu(cx);
                        this.delete_task(task_id, window, cx);
                    }),
                ));
        }
        ContextTarget::Habit(habit_id) => {
            let today = today_epoch_day();
            items = items
                .child(menu_item(
                    "ctx-habit-edit",
                    "icons/file-text.svg",
                    s.habits_edit,
                    false,
                    cx,
                    cx.listener(move |this, _, window, cx| {
                        this.close_context_menu(cx);
                        this.open_edit_habit(habit_id, window, cx);
                    }),
                ))
                .child(menu_item(
                    "ctx-habit-toggle",
                    "icons/circle-check.svg",
                    s.filter_today,
                    false,
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        this.close_context_menu(cx);
                        this.toggle_habit_today(habit_id, today, cx);
                    }),
                ))
                .child(sep())
                .child(menu_item(
                    "ctx-habit-del",
                    "icons/trash-2.svg",
                    s.btn_delete,
                    true,
                    cx,
                    cx.listener(move |this, _, window, cx| {
                        this.close_context_menu(cx);
                        this.delete_habit(habit_id, window, cx);
                    }),
                ));
        }
        ContextTarget::Note { id, in_trash } => {
            if in_trash {
                items = items
                    .child(menu_item(
                        "ctx-note-restore",
                        "icons/undo-2.svg",
                        s.notes_restore,
                        false,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.close_context_menu(cx);
                            this.restore_note(id, cx);
                        }),
                    ))
                    .child(sep())
                    .child(menu_item(
                        "ctx-note-purge",
                        "icons/trash-2.svg",
                        s.btn_delete,
                        true,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.close_context_menu(cx);
                            this.delete_note_forever(id, cx);
                        }),
                    ));
            } else {
                items = items
                    .child(menu_item(
                        "ctx-note-edit",
                        "icons/file-text.svg",
                        s.notes_edit,
                        false,
                        cx,
                        cx.listener(move |this, _, window, cx| {
                            this.close_context_menu(cx);
                            this.open_edit_note(id, window, cx);
                        }),
                    ))
                    .child(menu_item(
                        "ctx-note-pin",
                        "icons/pin.svg",
                        s.notes_pin,
                        false,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.close_context_menu(cx);
                            this.toggle_note_pin(id, cx);
                        }),
                    ))
                    .child(menu_item(
                        "ctx-note-task",
                        "icons/circle-check.svg",
                        s.notes_to_task,
                        false,
                        cx,
                        cx.listener(move |this, _, window, cx| {
                            this.close_context_menu(cx);
                            this.convert_note_to_task(id, window, cx);
                        }),
                    ))
                    .child(sep())
                    .child(menu_item(
                        "ctx-note-trash",
                        "icons/trash-2.svg",
                        s.notes_trash,
                        true,
                        cx,
                        cx.listener(move |this, _, window, cx| {
                            this.close_context_menu(cx);
                            this.soft_delete_note(id, window, cx);
                        }),
                    ));
            }
        }
    }

    let mut panel = div()
        .id("ctx-menu-panel")
        .absolute()
        .left(left_px)
        .top(top_px)
        .w(px(menu_w))
        .p(px(5.))
        .rounded(px(12.))
        .bg(popover_fill(cx))
        .border_1()
        .border_color(theme.border)
        .shadow_lg()
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .on_mouse_down(gpui::MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .child(items);

    if blurring(cx) {
        panel = panel.frost();
    }

    div()
        .id("ctx-menu-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _, _, cx| {
            cx.stop_propagation();
            this.close_context_menu(cx);
        }))
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.close_context_menu(cx);
            }),
        )
        .child(panel)
        .into_any_element()
}
