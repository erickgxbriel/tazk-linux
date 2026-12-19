use gpui::prelude::*;
use gpui::{div, App, Div};

use crate::theme::ActiveTheme as _;

/// Translucent content card with subtle hairline border.
pub fn glass_card(cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .rounded(theme.radius_lg)
        .bg(theme.card_fill())
        .border_1()
        .border_color(theme.border)
        .p(theme.metrics.pad_md)
}
