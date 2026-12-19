use gpui::prelude::*;
use gpui::{div, px, App, ClickEvent, Div, ElementId, FontWeight, SharedString, Stateful};

use crate::theme::ActiveTheme as _;
use crate::ui::glass::{blurring, Glass as _};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    #[default]
    Secondary,
    Ghost,
    Danger,
    Glass,
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: ButtonVariant,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut gpui::Window, &mut App) + 'static,
) -> Stateful<Div> {
    let theme = cx.theme();
    let label_str: SharedString = label.into();

    let (bg, fg, border, hover_bg) = match variant {
        ButtonVariant::Primary => (
            theme.primary,
            theme.primary_foreground,
            theme.primary,
            theme.primary_hover,
        ),
        ButtonVariant::Secondary => (
            theme.secondary,
            theme.foreground,
            theme.border,
            theme.secondary_hover,
        ),
        ButtonVariant::Ghost => (
            gpui::transparent_black(),
            theme.muted_foreground,
            gpui::transparent_black(),
            theme.secondary_hover,
        ),
        ButtonVariant::Danger => (
            theme.danger,
            theme.danger_foreground,
            theme.status_error.opacity(0.45),
            theme.danger.opacity(0.85),
        ),
        ButtonVariant::Glass => (
            theme
                .popover
                .opacity(if blurring(cx) { 0.28 } else { 0.85 }),
            theme.foreground,
            theme.border,
            theme.secondary_hover,
        ),
    };

    let mut el = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(theme.metrics.control_height)
        .px(px(14.))
        .rounded(theme.radius)
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_color(fg)
        .text_size(theme.metrics.text_sm)
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .active(|s| s.opacity(0.82))
        .on_click(on_click)
        .child(label_str);

    if matches!(variant, ButtonVariant::Glass) && blurring(cx) {
        el = el.frost();
    }

    el
}

pub fn icon_pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut gpui::Window, &mut App) + 'static,
) -> Stateful<Div> {
    let theme = cx.theme();
    let label_str: SharedString = label.into();
    let bg = if active {
        theme.primary
    } else {
        theme.secondary
    };
    let fg = if active {
        theme.primary_foreground
    } else {
        theme.muted_foreground
    };
    let border = if active { theme.primary } else { theme.border };
    let hover = if active {
        theme.primary_hover
    } else {
        theme.secondary_hover
    };

    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(theme.metrics.control_height_sm)
        .px(px(12.))
        .rounded(theme.radius_sm)
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_color(fg)
        .text_size(theme.metrics.text_xs)
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(|s| s.opacity(0.82))
        .on_click(on_click)
        .child(label_str)
}
