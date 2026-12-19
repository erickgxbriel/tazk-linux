use gpui::prelude::*;
use gpui::{
    App, Context, FocusHandle, KeyDownEvent, SharedString, Window, div, px,
};

use crate::theme::ActiveTheme as _;

/// Simple glass-styled editable text field driven by keyboard events and `FocusHandle`.
#[allow(clippy::too_many_arguments)]
pub fn text_field<V: 'static>(
    id: &'static str,
    value: &str,
    placeholder: &str,
    focus: &FocusHandle,
    focused: bool,
    window: &Window,
    cx: &mut Context<V>,
    on_edit: impl Fn(&mut V, KeyDownEvent, &mut Window, &mut Context<V>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let display: SharedString = if value.is_empty() {
        placeholder.to_string().into()
    } else {
        value.to_string().into()
    };
    let text_color = if value.is_empty() {
        theme.muted_foreground
    } else {
        theme.foreground
    };
    let border_color = if focused {
        theme.primary.opacity(0.75)
    } else {
        theme.border
    };
    let bg = if focused {
        theme.popover.opacity(0.92)
    } else {
        theme.secondary
    };

    let focus_clone = focus.clone();
    let _ = window;

    div()
        .id(id)
        .track_focus(focus)
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .min_h(theme.metrics.control_height)
        .px(px(12.))
        .py(px(6.))
        .rounded(theme.radius)
        .border_1()
        .border_color(border_color)
        .bg(bg)
        .text_size(theme.metrics.text_sm)
        .text_color(text_color)
        .cursor_text()
        .on_click(move |_, window, cx| {
            focus_clone.focus(window, cx);
        })
        .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
            on_edit(this, ev.clone(), window, cx);
        }))
        .child(
            div()
                .flex_1()
                .overflow_hidden()
                .child(display),
        )
        .when(focused, |this| {
            this.child(
                div()
                    .w(px(1.5))
                    .h(px(14.))
                    .bg(theme.primary.opacity(0.9)),
            )
        })
}

/// Applies a keyboard event to a mutable String buffer (supports UTF-8, Backspace, Ctrl+V, Space).
/// Returns true if the event was handled and mutated or consumed the text.
pub fn apply_key_to_buffer(buf: &mut String, ev: &KeyDownEvent, cx: &App) -> bool {
    let key = ev.keystroke.key.as_str();
    let mods = ev.keystroke.modifiers;

    if mods.control && key.eq_ignore_ascii_case("v") {
        if let Some(item) = cx.read_from_clipboard() {
            if let Some(text) = item.text() {
                buf.push_str(&text.replace('\r', ""));
                return true;
            }
        }
        return true;
    }
    if mods.control && key.eq_ignore_ascii_case("a") {
        return true;
    }
    if mods.control || mods.alt || mods.platform {
        return false;
    }

    match key {
        "backspace" => {
            buf.pop();
            true
        }
        "space" => {
            buf.push(' ');
            true
        }
        _ => {
            if let Some(ch) = ev.keystroke.key_char.as_deref() {
                if !ch.is_empty() && ch.chars().all(|c| !c.is_control()) {
                    buf.push_str(ch);
                    return true;
                }
            }
            if key.chars().count() == 1 {
                if mods.shift {
                    buf.push_str(&key.to_uppercase());
                } else {
                    buf.push_str(key);
                }
                return true;
            }
            false
        }
    }
}
