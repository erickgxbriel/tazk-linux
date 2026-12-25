use chrono::{Datelike, NaiveDate};
use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, Window};

use crate::app::TazkApp;
use crate::domain::recurrence::{date_to_epoch_day, epoch_day_to_date, today_epoch_day};
use crate::domain::streaks::is_scheduled_on;
use crate::i18n::strings;
use crate::icons::icon;
use crate::theme::ActiveTheme as _;
use crate::ui::components::badge::badge;
use crate::ui::components::button::{button, icon_pill, ButtonVariant};
use crate::ui::components::card::glass_card;
use crate::ui::motion::Rising as _;

pub fn render_calendar(
    app: &TazkApp,
    _window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> impl IntoElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let today = today_epoch_day();
    let selected = app.selected_calendar_day;
    let selected_date = epoch_day_to_date(selected);

    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(theme.metrics.gap_sm)
                .child(
                    div()
                        .text_size(theme.metrics.text_2xl)
                        .font_weight(FontWeight::BOLD)
                        .child(format!(
                            "{} · {}",
                            s.tab_calendar,
                            selected_date.format("%b %Y")
                        )),
                )
                .child(icon_pill(
                    "cal-mode-week",
                    s.cal_week,
                    !app.calendar_month_mode,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.calendar_month_mode = false;
                        this.prefs.calendar_month_mode = false;
                        let _ = this.prefs.save();
                        cx.notify();
                    }),
                ))
                .child(icon_pill(
                    "cal-mode-month",
                    s.cal_month,
                    app.calendar_month_mode,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.calendar_month_mode = true;
                        this.prefs.calendar_month_mode = true;
                        let _ = this.prefs.save();
                        cx.notify();
                    }),
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(theme.metrics.gap_xs)
                .child(button(
                    "cal-prev",
                    "‹",
                    ButtonVariant::Glass,
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        if this.calendar_month_mode {
                            this.selected_calendar_day =
                                shift_month(this.selected_calendar_day, -1);
                        } else {
                            this.selected_calendar_day -= 7;
                        }
                        cx.notify();
                    }),
                ))
                .child(button(
                    "cal-today",
                    s.calendar_today,
                    ButtonVariant::Glass,
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        this.selected_calendar_day = today;
                        cx.notify();
                    }),
                ))
                .child(button(
                    "cal-next",
                    "›",
                    ButtonVariant::Glass,
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        if this.calendar_month_mode {
                            this.selected_calendar_day = shift_month(this.selected_calendar_day, 1);
                        } else {
                            this.selected_calendar_day += 7;
                        }
                        cx.notify();
                    }),
                )),
        );

    let calendar_grid = if app.calendar_month_mode {
        render_month_grid(app, selected_date, today, selected, cx).into_any_element()
    } else {
        render_week_strip(app, today, selected, cx).into_any_element()
    };

    let day_tasks: Vec<_> = app
        .tasks
        .iter()
        .filter(|t| t.due_date_epoch_day == Some(selected))
        .cloned()
        .collect();
    let day_habits: Vec<_> = app
        .habits
        .iter()
        .filter(|h| is_scheduled_on(h, selected))
        .cloned()
        .collect();

    let mut content = div().flex().flex_col().gap(theme.metrics.gap_md);
    if day_tasks.is_empty() && day_habits.is_empty() {
        content = content.child(
            glass_card(cx).items_center().py(px(36.)).child(
                div()
                    .text_size(theme.metrics.text_sm)
                    .text_color(theme.muted_foreground)
                    .child(s.calendar_empty),
            ),
        );
    } else {
        if !day_tasks.is_empty() {
            let mut section = glass_card(cx).gap(theme.metrics.gap_sm).child(
                div()
                    .text_size(theme.metrics.text_sm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child(s.timeline_tasks),
            );
            for t in day_tasks {
                let tid = t.id;
                let time_badge = t.due_time_minutes.map(|m| {
                    if let Some(dur) = t.duration_minutes {
                        let end = m + dur;
                        format!(
                            "{:02}:{:02}–{:02}:{:02} ({dur}m)",
                            m / 60,
                            m % 60,
                            (end / 60) % 24,
                            end % 60
                        )
                    } else {
                        format!("{:02}:{:02}", m / 60, m % 60)
                    }
                });
                let min_height = t
                    .duration_minutes
                    .map(|d| (38.0 + (d as f32 / 15.0) * 10.0).min(130.0))
                    .unwrap_or(40.0);

                section = section.child(
                    div()
                        .id(("cal-task", tid as usize))
                        .flex()
                        .items_center()
                        .justify_between()
                        .min_h(px(min_height))
                        .p(px(10.))
                        .rounded(theme.radius)
                        .bg(theme.secondary)
                        .border_l_2()
                        .border_color(if t.duration_minutes.is_some() {
                            theme.status_info
                        } else {
                            gpui::transparent_black()
                        })
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.secondary_hover))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_edit_task(tid, window, cx);
                        }))
                        .child(
                            div()
                                .text_size(theme.metrics.text_sm)
                                .when(t.is_completed, |this| {
                                    this.line_through().text_color(theme.muted_foreground)
                                })
                                .child(t.title),
                        )
                        .when_some(time_badge, |this, tb| {
                            this.child(badge(tb, theme.status_info, cx))
                        }),
                );
            }
            content = content.child(section);
        }

        if !day_habits.is_empty() {
            let mut section = glass_card(cx).gap(theme.metrics.gap_sm).child(
                div()
                    .text_size(theme.metrics.text_sm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child(s.timeline_habits),
            );
            for h in day_habits {
                let hid = h.id;
                let done = app
                    .habit_logs
                    .iter()
                    .any(|l| l.habit_id == hid && l.epoch_day == selected);
                section = section.child(
                    div()
                        .id(("cal-habit", hid as usize))
                        .flex()
                        .items_center()
                        .justify_between()
                        .p(px(10.))
                        .rounded(theme.radius)
                        .bg(theme.secondary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.secondary_hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_habit_today(hid, selected, cx);
                        }))
                        .child(div().text_size(theme.metrics.text_sm).child(h.name))
                        .child(icon(
                            if done {
                                "icons/circle-check.svg"
                            } else {
                                "icons/sparkles.svg"
                            },
                            px(16.),
                            if done {
                                theme.status_success
                            } else {
                                theme.muted_foreground
                            },
                        )),
                );
            }
            content = content.child(section);
        }
    }

    div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_lg)
        .child(header)
        .child(calendar_grid)
        .child(content)
}

fn render_week_strip(
    app: &TazkApp,
    today: i64,
    selected: i64,
    cx: &mut Context<TazkApp>,
) -> impl IntoElement {
    let theme = *cx.theme();
    let week_start = selected - 3;
    let mut strip = div().flex().gap(theme.metrics.gap_sm);
    for offset in 0..7 {
        let day = week_start + offset;
        let date = epoch_day_to_date(day);
        let is_selected = day == selected;
        let is_today = day == today;
        let count = app
            .tasks
            .iter()
            .filter(|t| !t.is_completed && t.due_date_epoch_day == Some(day))
            .count();

        strip = strip.child(
            div()
                .id(("cal-day", offset as usize))
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .py(px(12.))
                .rounded(theme.radius_lg)
                .border_1()
                .border_color(if is_today && !is_selected {
                    theme.primary.opacity(0.55)
                } else {
                    theme.border
                })
                .bg(if is_selected {
                    theme.primary
                } else {
                    theme.card_fill()
                })
                .cursor_pointer()
                .hover(move |s| {
                    if is_selected {
                        s
                    } else {
                        s.bg(theme.secondary_hover)
                    }
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected_calendar_day = day;
                    cx.notify();
                }))
                .child(
                    div()
                        .text_size(theme.metrics.text_xs)
                        .text_color(if is_selected {
                            theme.primary_foreground.opacity(0.75)
                        } else {
                            theme.muted_foreground
                        })
                        .child(date.format("%a").to_string()),
                )
                .child(
                    div()
                        .text_size(theme.metrics.text_lg)
                        .font_weight(FontWeight::BOLD)
                        .text_color(if is_selected {
                            theme.primary_foreground
                        } else {
                            theme.foreground
                        })
                        .child(format!("{}", date.day())),
                )
                .child(
                    div()
                        .w(px(6.))
                        .h(px(6.))
                        .rounded(px(999.))
                        .bg(if count > 0 {
                            if is_selected {
                                theme.primary_foreground
                            } else {
                                theme.status_info
                            }
                        } else {
                            gpui::transparent_black()
                        }),
                )
                .rising_staggered(("cal-day-rise", offset as usize), offset as usize),
        );
    }
    strip
}

fn render_month_grid(
    app: &TazkApp,
    selected_date: NaiveDate,
    today: i64,
    selected: i64,
    cx: &mut Context<TazkApp>,
) -> impl IntoElement {
    let theme = *cx.theme();
    let first = NaiveDate::from_ymd_opt(selected_date.year(), selected_date.month(), 1)
        .unwrap_or(selected_date);
    let start_offset = first.weekday().num_days_from_sunday() as i64;
    let grid_start = date_to_epoch_day(first) - start_offset;

    let s = strings(app.prefs.language);
    let mut rows = glass_card(cx).gap(px(6.));
    // Grid starts on Sunday (`num_days_from_sunday()`), so rotate Mon..Sun names.
    let mut head = div().flex().gap(px(6.));
    for wd_idx in [6, 0, 1, 2, 3, 4, 5] {
        let label = s
            .weekday_short_names
            .get(wd_idx)
            .and_then(|name| name.chars().next())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        head = head.child(
            div()
                .flex_1()
                .flex()
                .justify_center()
                .text_size(theme.metrics.text_xs)
                .text_color(theme.muted_foreground)
                .child(label),
        );
    }
    rows = rows.child(head);

    for week in 0..6 {
        let mut row = div().flex().gap(px(6.));
        for col in 0..7 {
            let idx = week * 7 + col;
            let day = grid_start + idx as i64;
            let date = epoch_day_to_date(day);
            let in_month = date.month() == selected_date.month();
            let is_selected = day == selected;
            let is_today = day == today;
            let load = app
                .tasks
                .iter()
                .filter(|t| !t.is_completed && t.due_date_epoch_day == Some(day))
                .count();

            row = row.child(
                div()
                    .id(("month-day", idx as usize))
                    .flex_1()
                    .h(px(46.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(2.))
                    .rounded(theme.radius_sm)
                    .border_1()
                    .border_color(if is_today && !is_selected {
                        theme.primary.opacity(0.6)
                    } else {
                        gpui::transparent_black()
                    })
                    .bg(if is_selected {
                        theme.primary
                    } else if in_month {
                        theme.secondary.opacity(0.6)
                    } else {
                        gpui::transparent_black()
                    })
                    .cursor_pointer()
                    .hover(move |s| {
                        if is_selected {
                            s
                        } else {
                            s.bg(theme.secondary_hover)
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_calendar_day = day;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(theme.metrics.text_xs)
                            .font_weight(if is_today || is_selected {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if is_selected {
                                theme.primary_foreground
                            } else if in_month {
                                theme.foreground
                            } else {
                                theme.muted_foreground.opacity(0.45)
                            })
                            .child(format!("{}", date.day())),
                    )
                    .when(load > 0, |this| {
                        this.child(
                            div()
                                .text_size(px(9.))
                                .text_color(if is_selected {
                                    theme.primary_foreground
                                } else {
                                    theme.status_info
                                })
                                .child(format!("{load}")),
                        )
                    }),
            );
        }
        rows = rows.child(row);
    }

    rows
}

fn shift_month(epoch_day: i64, delta_months: i32) -> i64 {
    let d = epoch_day_to_date(epoch_day);
    let total = d.year() * 12 + (d.month() as i32 - 1) + delta_months;
    let new_year = total.div_euclid(12);
    let new_month = (total.rem_euclid(12) + 1) as u32;
    let max_day = days_in_month(new_year, new_month);
    let new_day = d.day().min(max_day);
    NaiveDate::from_ymd_opt(new_year, new_month, new_day)
        .map(date_to_epoch_day)
        .unwrap_or(epoch_day)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next.and_then(|n| n.pred_opt())
        .map(|d| d.day())
        .unwrap_or(30)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_month_handles_leap_years_and_year_rollover() {
        let jan31 = date_to_epoch_day(NaiveDate::from_ymd_opt(2024, 1, 31).unwrap());
        let feb = epoch_day_to_date(shift_month(jan31, 1));
        assert_eq!((feb.year(), feb.month(), feb.day()), (2024, 2, 29));

        let dec15 = date_to_epoch_day(NaiveDate::from_ymd_opt(2026, 12, 15).unwrap());
        let jan_next = epoch_day_to_date(shift_month(dec15, 1));
        assert_eq!(
            (jan_next.year(), jan_next.month(), jan_next.day()),
            (2027, 1, 15)
        );

        let jan15 = date_to_epoch_day(NaiveDate::from_ymd_opt(2026, 1, 15).unwrap());
        let dec_prev = epoch_day_to_date(shift_month(jan15, -1));
        assert_eq!(
            (dec_prev.year(), dec_prev.month(), dec_prev.day()),
            (2025, 12, 15)
        );
    }
}
