use gpui::{px, rgb, rgba, App, Global, Hsla, Pixels, WindowBackgroundAppearance};

use crate::data::prefs::UserPrefs;
use crate::ui::metrics::Metrics;

/// Whether the compositor can make the window see-through on its own (e.g. Hyprland/KWin).
pub const COMPOSITOR_OPACITY: bool = cfg!(any(target_os = "linux", target_os = "freebsd"));
const SYSTEM_FILLS: bool = cfg!(target_os = "windows");

/// Alpha floors and weights for translucent dark surfaces.
pub const SURFACE_FLOOR: f32 = 0.2;
pub const HEADER_FLOOR: f32 = 0.15;
pub const EDGE_FLOOR: f32 = 0.2;
const SURFACE_WEIGHT: f32 = 0.68;
const HEADER_WEIGHT: f32 = 0.5;
const CLEAR_RAMP: f32 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rounding {
    Square,
    Subtle,
    #[default]
    Rounded,
    Round,
}

#[allow(dead_code)]
impl Rounding {
    pub const ALL: [Self; 4] = [Self::Square, Self::Subtle, Self::Rounded, Self::Round];

    pub fn id(self) -> &'static str {
        match self {
            Self::Square => "square",
            Self::Subtle => "subtle",
            Self::Rounded => "rounded",
            Self::Round => "round",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "square" => Self::Square,
            "subtle" => Self::Subtle,
            "round" => Self::Round,
            _ => Self::Rounded,
        }
    }

    pub fn radius(self) -> Pixels {
        match self {
            Self::Square => px(0.),
            Self::Subtle => px(6.),
            Self::Rounded => px(10.),
            Self::Round => px(18.),
        }
    }
}

/// Whether the platform/compositor blurs the desktop behind a see-through window.
#[derive(Clone, Copy, Debug)]
pub struct WindowBlur(bool);

impl Global for WindowBlur {}

impl WindowBlur {
    pub fn supported(cx: &App) -> bool {
        cx.try_global::<Self>().is_some_and(|blur| blur.0)
    }

    pub fn update(window: &gpui::Window, cx: &mut App) {
        let supported = window.is_background_blur_supported();
        if !cx.has_global::<Self>() || Self::supported(cx) != supported {
            cx.set_global(Self(supported));
        }
    }
}

/// Requests native compositor blur cleanly when transparency is enabled.
pub fn backdrop(blur_window: bool, transparent: bool) -> WindowBackgroundAppearance {
    match blur_window && (transparent || COMPOSITOR_OPACITY) {
        true => WindowBackgroundAppearance::Blurred,
        false => match SYSTEM_FILLS && !transparent {
            true => WindowBackgroundAppearance::Opaque,
            false => WindowBackgroundAppearance::Transparent,
        },
    }
}

/// Computes effective fill opacity under adjustable window transparency, honoring the floor.
pub fn surface_alpha(base_alpha: f32, window_opacity: f32, weight: f32, floor: f32) -> f32 {
    let transparency = (1.0 - window_opacity).clamp(0.0, 1.0);
    let ramp = (transparency / CLEAR_RAMP).clamp(0.0, 1.0);
    let effective_weight = 1.0 - (1.0 - weight) * ramp;
    let scaled = base_alpha * effective_weight * (1.0 - transparency * 0.45);
    let min_alpha = base_alpha.min(floor);
    scaled.clamp(min_alpha, 1.0)
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub background: Hsla,
    pub foreground: Hsla,
    pub border: Hsla,
    pub muted: Hsla,
    pub overlay: Hsla,
    pub muted_foreground: Hsla,
    pub secondary: Hsla,
    pub secondary_hover: Hsla,
    pub secondary_active: Hsla,
    pub primary: Hsla,
    pub primary_foreground: Hsla,
    pub primary_hover: Hsla,
    pub danger: Hsla,
    pub danger_foreground: Hsla,
    pub popover: Hsla,
    pub popover_foreground: Hsla,
    pub sidebar: Hsla,
    pub sidebar_accent: Hsla,
    pub sidebar_border: Hsla,
    pub header_bg: Hsla,
    pub status_error: Hsla,
    pub status_success: Hsla,
    pub status_warning: Hsla,
    pub status_info: Hsla,
    pub radius: Pixels,
    pub radius_sm: Pixels,
    pub radius_lg: Pixels,
    pub metrics: Metrics,
    pub transparent: bool,
    pub opacity: f32,
    pub blur: bool,
    pub blur_window: bool,
    pub rounding: Rounding,
}

impl Global for Theme {}

impl Theme {
    /// Translucent dark palette with readable surface contrast.
    pub fn from_prefs(prefs: &UserPrefs) -> Self {
        let opacity = prefs.clamped_opacity();
        let transparent = opacity < 0.999;
        let rounding = Rounding::from_id(&prefs.rounding);
        let radius = rounding.radius();

        let bg: Hsla = rgb(0x030303).into();
        let sidebar_base: Hsla = rgb(0x030303).into();
        let secondary_base: Hsla = rgb(0x161618).into();
        let border_base: Hsla = rgba(0xffffff1a).into();
        let header_base: Hsla = rgb(0x0b0b0b).into();

        let s_alpha = surface_alpha(0.72, opacity, SURFACE_WEIGHT, SURFACE_FLOOR);
        let h_alpha = surface_alpha(0.78, opacity, HEADER_WEIGHT, HEADER_FLOOR);
        let e_alpha = (border_base.a + (1.0 - opacity) * 0.10).clamp(0.10, EDGE_FLOOR);

        Self {
            background: bg.opacity(opacity),
            foreground: rgb(0xfafafa).into(),
            border: Hsla {
                a: e_alpha,
                ..border_base
            },
            muted: rgb(0x262626).into(),
            overlay: rgba(0x0000008c).into(),
            muted_foreground: rgb(0x9a9aa0).into(),
            secondary: secondary_base.opacity(s_alpha),
            secondary_hover: rgba(0x3636367a).into(),
            secondary_active: rgba(0x4d4d4d88).into(),
            primary: rgb(0xfafafa).into(),
            primary_foreground: rgb(0x141416).into(),
            primary_hover: rgba(0xe5e5e5cc).into(),
            danger: rgb(0x7f1d1d).into(),
            danger_foreground: rgb(0xfef2f2).into(),
            popover: rgb(0x141414).into(),
            popover_foreground: rgb(0xfafafa).into(),
            sidebar: sidebar_base.opacity((opacity * 0.96).clamp(0.35, 1.0)),
            sidebar_accent: rgba(0x50505059).into(),
            sidebar_border: rgba(0xffffff14).into(),
            header_bg: header_base.opacity(h_alpha),
            status_error: rgb(0xff6369).into(),
            status_success: rgb(0x4ade80).into(),
            status_warning: rgb(0xfbbf24).into(),
            status_info: rgb(0x60a5fa).into(),
            radius,
            radius_sm: px((radius.to_f64() as f32 * 0.65).max(0.)),
            radius_lg: px((radius.to_f64() as f32 + 4.).min(24.)),
            metrics: Metrics::default(),
            transparent,
            opacity,
            blur: prefs.blur_enabled,
            blur_window: prefs.window_blur,
            rounding,
        }
    }

    pub fn window_background(&self) -> WindowBackgroundAppearance {
        backdrop(self.blur_window, self.transparent)
    }

    pub fn card_fill(&self) -> Hsla {
        if self.transparent {
            self.secondary
        } else {
            rgb(0x161618).into()
        }
    }
}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backdrop_selects_blurred_when_enabled() {
        assert_eq!(backdrop(true, true), WindowBackgroundAppearance::Blurred);
        assert_eq!(
            backdrop(false, true),
            WindowBackgroundAppearance::Transparent
        );
    }

    #[test]
    fn surface_alpha_never_drops_below_floor() {
        let a = surface_alpha(0.7, 0.35, SURFACE_WEIGHT, SURFACE_FLOOR);
        assert!(a >= SURFACE_FLOOR);
        assert!(a <= 1.0);
    }

    #[test]
    fn rounding_roundtrip_works() {
        for r in Rounding::ALL {
            assert_eq!(Rounding::from_id(r.id()), r);
        }
    }
}
