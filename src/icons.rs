use std::borrow::Cow;

use gpui::{svg, AssetSource, Hsla, Pixels, Result, SharedString, Styled as _, Svg};

const ICONS: &[(&str, &[u8])] = &[
    (
        "icons/arrow-up-down.svg",
        include_bytes!("../assets/icons/lucide/arrow-up-down.svg"),
    ),
    (
        "icons/bell.svg",
        include_bytes!("../assets/icons/lucide/bell.svg"),
    ),
    (
        "icons/calendar.svg",
        include_bytes!("../assets/icons/lucide/calendar.svg"),
    ),
    (
        "icons/check.svg",
        include_bytes!("../assets/icons/lucide/check.svg"),
    ),
    (
        "icons/chevron-left.svg",
        include_bytes!("../assets/icons/lucide/chevron-left.svg"),
    ),
    (
        "icons/chevron-right.svg",
        include_bytes!("../assets/icons/lucide/chevron-right.svg"),
    ),
    (
        "icons/circle-check.svg",
        include_bytes!("../assets/icons/lucide/circle-check.svg"),
    ),
    (
        "icons/clock.svg",
        include_bytes!("../assets/icons/lucide/clock.svg"),
    ),
    (
        "icons/code.svg",
        include_bytes!("../assets/icons/lucide/code.svg"),
    ),
    (
        "icons/code-xml.svg",
        include_bytes!("../assets/icons/lucide/code-xml.svg"),
    ),
    (
        "icons/download.svg",
        include_bytes!("../assets/icons/lucide/download.svg"),
    ),
    (
        "icons/file-text.svg",
        include_bytes!("../assets/icons/lucide/file-text.svg"),
    ),
    (
        "icons/gauge.svg",
        include_bytes!("../assets/icons/lucide/gauge.svg"),
    ),
    (
        "icons/highlighter.svg",
        include_bytes!("../assets/icons/lucide/highlighter.svg"),
    ),
    (
        "icons/layout-grid.svg",
        include_bytes!("../assets/icons/lucide/layout-grid.svg"),
    ),
    (
        "icons/list.svg",
        include_bytes!("../assets/icons/lucide/list.svg"),
    ),
    (
        "icons/list-ordered.svg",
        include_bytes!("../assets/icons/lucide/list-ordered.svg"),
    ),
    (
        "icons/minus.svg",
        include_bytes!("../assets/icons/lucide/minus.svg"),
    ),
    (
        "icons/pause.svg",
        include_bytes!("../assets/icons/lucide/pause.svg"),
    ),
    (
        "icons/pin.svg",
        include_bytes!("../assets/icons/lucide/pin.svg"),
    ),
    (
        "icons/play.svg",
        include_bytes!("../assets/icons/lucide/play.svg"),
    ),
    (
        "icons/plus.svg",
        include_bytes!("../assets/icons/lucide/plus.svg"),
    ),
    (
        "icons/quote.svg",
        include_bytes!("../assets/icons/lucide/quote.svg"),
    ),
    (
        "icons/repeat.svg",
        include_bytes!("../assets/icons/lucide/repeat.svg"),
    ),
    (
        "icons/search.svg",
        include_bytes!("../assets/icons/lucide/search.svg"),
    ),
    (
        "icons/square-check.svg",
        include_bytes!("../assets/icons/lucide/square-check.svg"),
    ),
    (
        "icons/settings.svg",
        include_bytes!("../assets/icons/lucide/settings.svg"),
    ),
    (
        "icons/sparkles.svg",
        include_bytes!("../assets/icons/lucide/sparkles.svg"),
    ),
    (
        "icons/stop.svg",
        include_bytes!("../assets/icons/lucide/stop.svg"),
    ),
    (
        "icons/trash-2.svg",
        include_bytes!("../assets/icons/lucide/trash-2.svg"),
    ),
    (
        "icons/undo-2.svg",
        include_bytes!("../assets/icons/lucide/undo-2.svg"),
    ),
    (
        "icons/upload.svg",
        include_bytes!("../assets/icons/lucide/upload.svg"),
    ),
    (
        "icons/x.svg",
        include_bytes!("../assets/icons/lucide/x.svg"),
    ),
];

/// Embedded Lucide icon pack + official Tazk Android app icon.
pub struct LucideAssets;

impl AssetSource for LucideAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect())
    }
}

/// Builds a crisp Lucide SVG icon tinted with `color`.
pub fn icon(path: &'static str, size: Pixels, color: Hsla) -> Svg {
    svg()
        .path(path)
        .size(size)
        .text_color(color)
        .flex_shrink_0()
}
