use gpui::prelude::*;
use gpui::{App, ClickEvent, Div, ElementId, SharedString, Stateful, div, px};

use crate::theme::ActiveTheme as _;

pub fn toggle_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
    disabled: bool,
    cx: &App,
    on_toggle: impl Fn(&ClickEvent, &mut gpui::Window, &mut App) + 'static,
) -> Stateful<Div> {
    let theme = cx.theme();
    let track_bg = if enabled && !disabled {
        theme.primary
    } else {
        theme.muted
    };
    let thumb_bg = if enabled && !disabled {
        theme.primary_foreground
    } else {
        theme.muted_foreground
    };

    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .gap(theme.metrics.gap_md)
        .py(px(6.))
        .px(px(10.))
        .rounded(theme.radius)
        .hover(|s| {
            if disabled {
                s
            } else {
                s.bg(theme.secondary_hover)
            }
        });

    if !disabled {
        row = row.cursor_pointer().on_click(on_toggle);
    } else {
        row = row.opacity(0.5);
    }

    let thumb = div()
        .w(px(16.))
        .h(px(16.))
        .rounded(px(999.))
        .bg(thumb_bg);

    let track = div()
        .w(px(36.))
        .h(px(20.))
        .p(px(2.))
        .rounded(px(999.))
        .bg(track_bg)
        .flex()
        .items_center()
        .when(enabled, |this| this.justify_end())
        .when(!enabled, |this| this.justify_start())
        .child(thumb);

    row.child(
        div()
            .text_size(theme.metrics.text_sm)
            .text_color(theme.foreground)
            .child(label.into()),
    )
    .child(track)
}
