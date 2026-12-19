use gpui::prelude::*;
use gpui::{div, px, AnyElement, App, ClickEvent, Pixels};

use crate::theme::ActiveTheme as _;
use crate::ui::glass::{blurring, popover_fill, Glass as _};
use crate::ui::motion::{Fading as _, Rising as _};

/// Full-window blurred modal overlay backdrop hosting a frosted popover card.
/// Keeps the backdrop blur in a separate `fading` sibling underneath the `rising` panel
/// so the renderer never drops the backdrop inside a paint-filtered entrance layer.
pub fn modal_overlay(
    id: &'static str,
    width: Pixels,
    cx: &App,
    on_close: impl Fn(&ClickEvent, &mut gpui::Window, &mut App) + 'static,
    body: impl IntoElement,
) -> AnyElement {
    let theme = cx.theme();
    let mut backdrop = div()
        .id((id, 0u32))
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .p(px(28.))
        .bg(theme.overlay)
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(gpui::MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_click(move |ev, window, cx| {
            cx.stop_propagation();
            on_close(ev, window, cx);
        });

    if blurring(cx) {
        backdrop = backdrop.backdrop_blur(px(10.));
    }

    let frost_layer = div()
        .absolute()
        .inset_0()
        .rounded(theme.radius_lg)
        .bg(popover_fill(cx))
        .border_1()
        .border_color(theme.border)
        .shadow_lg()
        .when(blurring(cx), |this| this.frost())
        .fading((id, 3u32));

    let content_layer = div()
        .relative()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_md)
        .p(theme.metrics.pad_lg)
        .text_color(theme.popover_foreground)
        .child(body)
        .rising((id, 2u32));

    let scroll_layer = div()
        .id((id, 4u32))
        .relative()
        .w_full()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(content_layer);

    let panel = div()
        .id((id, 1u32))
        .relative()
        .flex()
        .flex_col()
        .w(width)
        .max_w_full()
        .max_h_full()
        .overflow_hidden()
        .rounded(theme.radius_lg)
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(gpui::MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(frost_layer)
        .child(scroll_layer);

    backdrop.child(panel).into_any_element()
}
