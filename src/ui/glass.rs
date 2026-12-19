use gpui::prelude::*;
use gpui::{div, px, App, Hsla, Pixels};

use crate::theme::{ActiveTheme as _, WindowBlur};

/// Calibrated fill, blur, and saturation constants for glass surfaces.
#[allow(dead_code)]
pub const GLASS_FILL: f32 = 0.2;
pub const GLASS_BLUR: Pixels = px(8.);
pub const POPOVER_FILL: f32 = 0.82;
#[allow(dead_code)]
pub const BAR_FILL: f32 = 0.7;
#[allow(dead_code)]
pub const BAR_BLUR: Pixels = px(18.);
#[allow(dead_code)]
pub const BAR_SATURATION: f32 = 1.8;

/// Whether optional frosted glass effects are currently active.
pub fn blurring(cx: &App) -> bool {
    cx.theme().blur && WindowBlur::supported(cx)
}

/// Fill for context menus, modals, and raised translucent panels.
/// Falls back to an opaque fill when blur is disabled to preserve contrast.
pub fn popover_fill(cx: &App) -> Hsla {
    let theme = cx.theme();
    if blurring(cx) {
        theme.popover.opacity(POPOVER_FILL)
    } else {
        theme.popover
    }
}

/// Frosted glass surface helpers.
#[allow(dead_code)]
pub trait Glass: Styled + Sized {
    /// Lightweight frosted control (faint fill + 8px backdrop blur when enabled).
    fn glass(self, cx: &App) -> Self {
        let theme = cx.theme();
        if blurring(cx) {
            self.bg(theme.popover.opacity(GLASS_FILL))
                .backdrop_blur(GLASS_BLUR)
        } else {
            self.bg(theme.secondary)
        }
    }

    /// Raised panel / modal surface with high contrast and glass frost.
    fn popover_surface(self, cx: &App) -> Self {
        let theme = cx.theme();
        let el = self
            .bg(popover_fill(cx))
            .text_color(theme.popover_foreground)
            .border_1()
            .border_color(theme.border);
        if blurring(cx) {
            el.frost()
        } else {
            el
        }
    }

    /// Pinned bar / sidebar / header surface: wide blur + saturation + tinted glass.
    fn bar_surface(self, cx: &App) -> Self {
        let theme = cx.theme();
        if !blurring(cx) {
            return self.bg(theme.header_bg);
        }
        let tint = theme.popover.opacity(theme.opacity);
        self.backdrop_blur(BAR_BLUR)
            .backdrop_saturate(BAR_SATURATION)
            .backdrop_tint(tint, BAR_FILL)
    }

    /// Adaptive pinned glass: uses bar material on translucent windows, popover on opaque.
    fn pinned_glass(self, cx: &App) -> Self {
        if cx.theme().transparent {
            self.bar_surface(cx)
        } else {
            self.popover_surface(cx)
        }
    }

    /// Applies the standard 8px glass blur.
    fn frost(self) -> Self {
        self.backdrop_blur(GLASS_BLUR)
    }

    /// Places a rounded frost backdrop behind later children of a relative container.
    fn frost_under(self, radius: Pixels) -> Self
    where
        Self: ParentElement,
    {
        self.child(div().absolute().inset_0().rounded(radius).frost())
    }
}

impl<T: Styled> Glass for T {}
