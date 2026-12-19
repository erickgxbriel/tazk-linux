use gpui::prelude::*;
use gpui::{App, Div, FontWeight, Hsla, SharedString, div, px};

use crate::theme::ActiveTheme as _;

pub fn badge(label: impl Into<SharedString>, color: Hsla, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .items_center()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(999.))
        .bg(color.opacity(0.18))
        .border_1()
        .border_color(color.opacity(0.38))
        .text_color(color)
        .text_size(theme.metrics.text_xs)
        .font_weight(FontWeight::MEDIUM)
        .child(label.into())
}
