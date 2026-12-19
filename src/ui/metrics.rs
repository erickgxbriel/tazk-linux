use gpui::{px, Pixels};

/// Layout and spacing tokens.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub sidebar_width: Pixels,
    pub header_height: Pixels,
    pub row_height: Pixels,
    pub control_height: Pixels,
    pub control_height_sm: Pixels,
    pub gap_xs: Pixels,
    pub gap_sm: Pixels,
    pub gap_md: Pixels,
    pub gap_lg: Pixels,
    pub pad_sm: Pixels,
    pub pad_md: Pixels,
    pub pad_lg: Pixels,
    pub text_xs: Pixels,
    pub text_sm: Pixels,
    pub text_base: Pixels,
    pub text_lg: Pixels,
    pub text_xl: Pixels,
    pub text_2xl: Pixels,
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            sidebar_width: px(228.),
            header_height: px(56.),
            row_height: px(42.),
            control_height: px(34.),
            control_height_sm: px(28.),
            gap_xs: px(4.),
            gap_sm: px(8.),
            gap_md: px(12.),
            gap_lg: px(20.),
            pad_sm: px(8.),
            pad_md: px(14.),
            pad_lg: px(22.),
            text_xs: px(11.),
            text_sm: px(12.5),
            text_base: px(14.),
            text_lg: px(16.),
            text_xl: px(20.),
            text_2xl: px(26.),
        }
    }
}
