use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, FontWeight, Window};

use crate::app::TazkApp;
use crate::theme::ActiveTheme as _;
use crate::ui::components::button::{button, ButtonVariant};
use crate::ui::components::modal::modal_overlay;

pub fn render_shortcuts_overlay(
    _app: &TazkApp,
    _window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> AnyElement {
    let theme = *cx.theme();

    let rows = [
        ("Ctrl + N", "New Task / Habit / Note"),
        ("Ctrl + 1–5", "Switch Tabs"),
        ("Ctrl + K", "Global Search"),
        ("Ctrl + ,", "Settings"),
        ("Ctrl + /", "Keyboard Shortcuts"),
        ("Ctrl + S", "Save Active Editor"),
        ("Ctrl + Z / Y", "Undo / Redo (Notes)"),
        ("Ctrl + A / C / X", "Select / Copy / Cut (Notes)"),
        ("Right Click / ⋯", "Item Context Menu"),
        ("Escape", "Close Menu or Modal"),
    ];

    let mut list = div().flex().flex_col().gap(px(6.));
    for (keys, desc) in rows {
        list = list.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(10.))
                .py(px(7.))
                .rounded(theme.radius_sm)
                .bg(theme.secondary.opacity(0.6))
                .child(
                    div()
                        .text_size(theme.metrics.text_sm)
                        .text_color(theme.foreground.opacity(0.9))
                        .child(desc),
                )
                .child(
                    div()
                        .px(px(7.))
                        .py(px(2.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(gpui::rgba(0xffffff0c))
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground)
                        .child(keys),
                ),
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
                        .text_size(theme.metrics.text_xl)
                        .font_weight(FontWeight::BOLD)
                        .child("Shortcuts"),
                )
                .child(button(
                    "btn-close-shortcuts",
                    "Esc",
                    ButtonVariant::Ghost,
                    cx,
                    cx.listener(|this, _, window, cx| {
                        this.close_overlay(window, cx);
                    }),
                )),
        )
        .child(list);

    modal_overlay(
        "shortcuts-modal",
        px(440.),
        cx,
        cx.listener(|this, _, window, cx| {
            this.close_overlay(window, cx);
        }),
        body,
    )
}
