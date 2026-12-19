use gpui::prelude::*;
use gpui::{Context, FontWeight, Window, div, px};

use crate::app::TazkApp;
use crate::domain::recurrence::today_epoch_day;
use crate::i18n::strings;
use crate::theme::ActiveTheme as _;
use crate::ui::components::button::{ButtonVariant, button};
use crate::ui::components::card::glass_card;
use crate::ui::components::modal::modal_overlay;

pub fn render_stats_overlay(
    app: &TazkApp,
    _window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> gpui::AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let today = today_epoch_day();

    let completed_tasks = app.tasks.iter().filter(|t| t.is_completed).count();
    let total_focus_min: i32 = app
        .focus_sessions
        .iter()
        .map(|f| f.net_focus_seconds / 60)
        .sum();
    let total_sessions = app.focus_sessions.len();
    let habits_done_today = app
        .habit_logs
        .iter()
        .filter(|l| l.epoch_day == today)
        .count();

    let stat_tile = |label: &'static str, value: String, accent: gpui::Hsla| {
        glass_card(cx)
            .flex_1()
            .gap(px(4.))
            .child(
                div()
                    .text_size(theme.metrics.text_xs)
                    .text_color(theme.muted_foreground)
                    .child(label),
            )
            .child(
                div()
                    .text_size(theme.metrics.text_2xl)
                    .font_weight(FontWeight::BOLD)
                    .text_color(accent)
                    .child(value),
            )
    };

    let body = div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_md)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme.metrics.text_xl)
                        .font_weight(FontWeight::BOLD)
                        .child(s.stats_title),
                )
                .child(button(
                    "stats-close",
                    s.btn_close,
                    ButtonVariant::Ghost,
                    cx,
                    cx.listener(|this, _, window, cx| {
                        this.close_overlay(window, cx);
                    }),
                )),
        )
        .child(
            div()
                .flex()
                .gap(theme.metrics.gap_sm)
                .child(stat_tile(
                    s.stats_completed_tasks,
                    completed_tasks.to_string(),
                    theme.status_success,
                ))
                .child(stat_tile(
                    s.focus_sessions,
                    total_sessions.to_string(),
                    theme.status_info,
                )),
        )
        .child(
            div()
                .flex()
                .gap(theme.metrics.gap_sm)
                .child(stat_tile(
                    s.stats_focus_total,
                    format!("{total_focus_min} min"),
                    theme.status_warning,
                ))
                .child(stat_tile(
                    s.stats_habits_today,
                    habits_done_today.to_string(),
                    theme.foreground,
                )),
        );

    modal_overlay(
        "stats-overlay",
        px(520.),
        cx,
        cx.listener(|this, _, window, cx| {
            this.close_overlay(window, cx);
        }),
        body,
    )
}
