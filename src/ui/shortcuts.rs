use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, FontWeight, Window};

use crate::app::TazkApp;
use crate::i18n::strings;
use crate::theme::ActiveTheme as _;
use crate::ui::components::button::{button, ButtonVariant};
use crate::ui::components::modal::modal_overlay;

pub fn render_shortcuts_overlay(
    app: &TazkApp,
    _window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);

    let rows = [
        ("Ctrl + N", s.shortcut_new_item),
        ("Ctrl + 1–5", s.shortcut_switch_tabs),
        ("Ctrl + K", s.shortcut_search),
        ("Ctrl + ,", s.shortcut_settings),
        ("Ctrl + /", s.shortcut_help),
        ("Ctrl + S", s.shortcut_save),
        ("Ctrl + Z / Y", s.shortcut_undo_redo),
        ("Ctrl + A / C / X", s.shortcut_clipboard),
        ("Right Click / ⋯", s.shortcut_context_menu),
        ("Escape", s.shortcut_escape),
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
                        .child(s.shortcuts_title),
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
