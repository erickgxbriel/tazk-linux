use chrono::{DateTime, Datelike as _, Local};
use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, Window};

use crate::app::TazkApp;
use crate::domain::recurrence::{date_to_epoch_day, epoch_day_to_date, today_epoch_day};
use crate::domain::streaks::{completed_days_for_habit, is_scheduled_on};
use crate::i18n::strings;
use crate::model::FocusSession;
use crate::theme::ActiveTheme as _;
use crate::ui::components::button::{button, ButtonVariant};
use crate::ui::components::card::glass_card;
use crate::ui::components::modal::modal_overlay;

/// Aggregates focused minutes for each of the last 7 days ending at `today`, oldest first.
pub fn focus_minutes_last_7_days(sessions: &[FocusSession], today: i64) -> [(i64, i32); 7] {
    let mut buckets = [(0i64, 0i32); 7];
    for (idx, offset) in (0..7).rev().enumerate() {
        buckets[idx] = (today - offset, 0);
    }
    for session in sessions {
        let Some(dt) = DateTime::from_timestamp_millis(session.ended_at_millis) else {
            continue;
        };
        let day = date_to_epoch_day(dt.with_timezone(&Local).date_naive());
        for (bucket_day, mins) in &mut buckets {
            if *bucket_day == day {
                *mins += session.net_focus_seconds / 60;
                break;
            }
        }
    }
    buckets
}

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

    let focus_7d = focus_minutes_last_7_days(&app.focus_sessions, today);
    let max_min = focus_7d.iter().map(|(_, m)| *m).max().unwrap_or(0).max(1);

    let mut week_scheduled = 0usize;
    let mut week_done = 0usize;
    for habit in &app.habits {
        let completed = completed_days_for_habit(habit, &app.habit_logs);
        for offset in 0..7 {
            let day = today - offset;
            if is_scheduled_on(habit, day) {
                week_scheduled += 1;
                if completed.contains(&day) {
                    week_done += 1;
                }
            }
        }
    }
    let habit_week_pct = (week_done * 100).checked_div(week_scheduled).unwrap_or(0);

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

    let mut bars_row = div().w_full().flex().items_end().gap(px(8.)).h(px(84.));
    for (day, mins) in focus_7d {
        let is_today = day == today;
        let wd_idx = epoch_day_to_date(day).weekday().num_days_from_monday() as usize;
        let wd_label = s.weekday_short_names.get(wd_idx).copied().unwrap_or("");
        let bar_h = if mins == 0 {
            px(4.)
        } else {
            px(((mins as f32 / max_min as f32) * 52.0).max(6.0))
        };
        bars_row =
            bars_row.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_end()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(if mins > 0 {
                                format!("{mins}m")
                            } else {
                                String::new()
                            }),
                    )
                    .child(div().w_full().max_w(px(36.)).h(bar_h).rounded(px(4.)).bg(
                        if mins == 0 {
                            gpui::rgba(0xffffff14).into()
                        } else if is_today {
                            theme.status_warning
                        } else {
                            theme.status_info.opacity(0.75)
                        },
                    ))
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(if is_today {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if is_today {
                                theme.foreground
                            } else {
                                theme.muted_foreground
                            })
                            .child(wd_label),
                    ),
            );
    }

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
        )
        .child(
            glass_card(cx)
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(theme.metrics.text_xs)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.muted_foreground)
                                .child(s.stats_focus_last_7d),
                        )
                        .child(
                            div()
                                .text_size(theme.metrics.text_xs)
                                .text_color(theme.status_success)
                                .child(format!(
                                    "{}: {week_done}/{week_scheduled} ({habit_week_pct}%)",
                                    s.stats_habits_week_rate
                                )),
                        ),
                )
                .child(bars_row),
        );

    modal_overlay(
        "stats-overlay",
        px(540.),
        cx,
        cx.listener(|this, _, window, cx| {
            this.close_overlay(window, cx);
        }),
        body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FocusMode;

    #[test]
    fn aggregates_focus_minutes_into_last_7_days() {
        let now_local = Local::now();
        let today = date_to_epoch_day(now_local.date_naive());
        let now_ms = now_local.timestamp_millis();
        let two_days_ago_ms = now_ms - 2 * 86_400_000;

        let sessions = vec![
            FocusSession {
                id: 1,
                task_id: None,
                mode: FocusMode::Pomodoro,
                planned_seconds: 1500,
                net_focus_seconds: 1500, // 25 min
                paused_seconds: 0,
                started_at_millis: now_ms - 1_500_000,
                ended_at_millis: now_ms,
                is_completed: true,
            },
            FocusSession {
                id: 2,
                task_id: None,
                mode: FocusMode::Stopwatch,
                planned_seconds: 0,
                net_focus_seconds: 600, // 10 min
                paused_seconds: 0,
                started_at_millis: two_days_ago_ms - 600_000,
                ended_at_millis: two_days_ago_ms,
                is_completed: true,
            },
        ];

        let buckets = focus_minutes_last_7_days(&sessions, today);
        assert_eq!(buckets[6], (today, 25));
        assert_eq!(buckets[4], (today - 2, 10));
        assert_eq!(buckets[0].1, 0);
    }
}
