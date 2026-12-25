use chrono::Datelike as _;
use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, Window};

use crate::app::{Overlay, TazkApp};
use crate::domain::recurrence::{epoch_day_to_date, today_epoch_day};
use crate::domain::streaks::{calculate_streak, completed_days_for_habit};
use crate::i18n::strings;
use crate::icons::icon;
use crate::model::{HabitFrequencyType, HabitSection};
use crate::theme::ActiveTheme as _;
use crate::ui::components::badge::badge;
use crate::ui::components::button::{button, icon_pill, ButtonVariant};
use crate::ui::components::card::glass_card;
use crate::ui::components::modal::modal_overlay;
use crate::ui::components::text_field::{apply_key_to_buffer, text_field};
use crate::ui::motion::{Pressing as _, PRESS_SCALE_CARD};

pub fn render_habits(
    app: &TazkApp,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> impl IntoElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let today = today_epoch_day();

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
                        .child(s.tab_habits),
                )
                .child(icon_pill(
                    "habits-compact-toggle",
                    s.habit_compact,
                    app.habits_compact_mode,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.habits_compact_mode = !this.habits_compact_mode;
                        this.prefs.habits_compact_mode = this.habits_compact_mode;
                        let _ = this.prefs.save();
                        cx.notify();
                    }),
                ))
                .child(button(
                    "habits-overview-btn",
                    s.habit_overview,
                    ButtonVariant::Glass,
                    cx,
                    cx.listener(|this, _, window, cx| {
                        this.open_overlay(Overlay::HabitsOverview, window, cx);
                    }),
                )),
        )
        .child(button(
            "btn-new-habit",
            format!("+ {}", s.habits_new),
            ButtonVariant::Primary,
            cx,
            cx.listener(|this, _, window, cx| {
                this.open_new_habit(window, cx);
            }),
        ));

    let mut list = div().w_full().flex().flex_col().gap(theme.metrics.gap_md);
    if app.habits.is_empty() {
        list = list.child(
            glass_card(cx).items_center().py(px(40.)).child(
                div()
                    .text_size(theme.metrics.text_lg)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(s.habits_empty),
            ),
        );
    } else {
        let sections = [
            (HabitSection::Morning, s.habit_section_morning),
            (HabitSection::Afternoon, s.habit_section_afternoon),
            (HabitSection::Evening, s.habit_section_evening),
            (HabitSection::Anytime, s.habit_section_anytime),
        ];

        for (sec, sec_label) in sections {
            let group: Vec<_> = app
                .habits
                .iter()
                .filter(|h| h.section == sec)
                .cloned()
                .collect();
            if group.is_empty() {
                continue;
            }
            let total_in_sec = group.len();
            let done_in_sec = group
                .iter()
                .filter(|h| {
                    let target = h.daily_target_count.max(1);
                    app.habit_logs
                        .iter()
                        .find(|l| l.habit_id == h.id && l.epoch_day == today)
                        .is_some_and(|l| l.progress_count >= target)
                })
                .count();
            let mut sec_col = div()
                .w_full()
                .flex()
                .flex_col()
                .gap(theme.metrics.gap_xs)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(theme.metrics.text_xs)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(div().text_color(theme.muted_foreground).child(sec_label))
                        .child(
                            div()
                                .text_color(if done_in_sec == total_in_sec {
                                    theme.status_success.opacity(0.85)
                                } else {
                                    theme.muted_foreground.opacity(0.7)
                                })
                                .child(format!("{done_in_sec}/{total_in_sec}")),
                        ),
                );

            for habit in group {
                let hid = habit.id;
                let target = habit.daily_target_count.max(1);
                let completed_days = completed_days_for_habit(&habit, &app.habit_logs);
                let progress_today = app
                    .habit_logs
                    .iter()
                    .find(|l| l.habit_id == hid && l.epoch_day == today)
                    .map(|l| l.progress_count)
                    .unwrap_or(0);
                let done_today = progress_today >= target;
                let streak = calculate_streak(&habit, &completed_days, today);

                let done_last_30 = (0..30)
                    .filter(|offset| completed_days.contains(&(today - offset)))
                    .count();
                let rate_30 = (done_last_30 * 100) / 30;
                let rate_color = if rate_30 >= 70 {
                    theme.status_success
                } else if rate_30 >= 40 {
                    theme.status_warning
                } else {
                    theme.muted_foreground
                };

                let mut compact_week_row = div().flex().items_center().gap(px(4.));
                for offset in (0..7).rev() {
                    let d = today - offset;
                    let is_today = offset == 0;
                    let completed = completed_days.contains(&d);
                    let wd_idx = epoch_day_to_date(d).weekday().num_days_from_monday() as usize;
                    let wd_letter = s
                        .weekday_short_names
                        .get(wd_idx)
                        .and_then(|name| name.chars().next())
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_default();
                    compact_week_row = compact_week_row.child(
                        div()
                            .id(("hweek-c", (hid as usize) * 10 + offset as usize))
                            .w(px(22.))
                            .h(px(22.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(if completed {
                                theme.status_success.opacity(0.65)
                            } else if is_today {
                                theme.foreground.opacity(0.45)
                            } else {
                                theme.border
                            })
                            .bg(if completed {
                                theme.status_success.opacity(0.24)
                            } else {
                                gpui::rgba(0xffffff08).into()
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(10.))
                            .font_weight(if is_today || completed {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if completed {
                                theme.status_success
                            } else if is_today {
                                theme.foreground
                            } else {
                                theme.muted_foreground.opacity(0.85)
                            })
                            .cursor_pointer()
                            .hover(move |st| st.bg(theme.secondary_hover))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_habit_today(hid, d, cx);
                            }))
                            .child(wd_letter),
                    );
                }

                let mut meta = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(theme.metrics.gap_xs);
                if app.habits_compact_mode {
                    if let (Some(h), Some(m)) = (habit.reminder_hour, habit.reminder_minute) {
                        meta = meta.child(badge(format!("{h:02}:{m:02}"), theme.status_info, cx));
                    }
                    if let Some(goal) = habit.goal_days {
                        let start = habit.start_epoch_day.unwrap_or(today);
                        let elapsed = (today - start + 1).clamp(1, goal as i64);
                        meta =
                            meta.child(badge(format!("{elapsed}/{goal}d"), theme.status_info, cx));
                    }
                } else {
                    let freq_label = match habit.frequency_type {
                        HabitFrequencyType::Daily => s.habit_freq_daily.to_string(),
                        HabitFrequencyType::SpecificDays => s.habit_freq_days.to_string(),
                        HabitFrequencyType::XPerWeek => {
                            format!("{}x {}", habit.target_per_week, s.habit_per_week_short)
                        }
                    };
                    meta = meta.child(badge(freq_label, theme.muted_foreground, cx));
                    meta = meta.child(badge(
                        format!("{streak} {}", s.habit_streak_days),
                        if streak > 0 {
                            theme.status_warning
                        } else {
                            theme.muted_foreground
                        },
                        cx,
                    ));
                    meta = meta.child(badge(format!("{rate_30}% 30d"), rate_color, cx));
                    if let (Some(h), Some(m)) = (habit.reminder_hour, habit.reminder_minute) {
                        meta = meta.child(badge(format!("{h:02}:{m:02}"), theme.status_info, cx));
                    }
                    if let Some(goal) = habit.goal_days {
                        let start = habit.start_epoch_day.unwrap_or(today);
                        let elapsed = (today - start + 1).clamp(1, goal as i64);
                        meta =
                            meta.child(badge(format!("{elapsed}/{goal}d"), theme.status_info, cx));
                    }
                }

                // Detailed mode lower strip: clickable 7-day letters + 28-day mini-heatmap
                let detail_strip = if app.habits_compact_mode {
                    None
                } else {
                    let mut week_row = div().flex().items_center().gap(px(6.));
                    for offset in (0..7).rev() {
                        let d = today - offset;
                        let is_today = offset == 0;
                        let completed = completed_days.contains(&d);
                        let wd_idx = epoch_day_to_date(d).weekday().num_days_from_monday() as usize;
                        let wd = s
                            .weekday_short_names
                            .get(wd_idx)
                            .and_then(|name| name.chars().next())
                            .map(|c| c.to_uppercase().to_string())
                            .unwrap_or_default();
                        week_row = week_row.child(
                            div()
                                .id(("hweek", (hid as usize) * 10 + offset as usize))
                                .w(px(26.))
                                .h(px(26.))
                                .rounded(px(7.))
                                .border_1()
                                .border_color(if completed {
                                    theme.status_success.opacity(0.6)
                                } else if is_today {
                                    theme.foreground.opacity(0.45)
                                } else {
                                    theme.border
                                })
                                .bg(if completed {
                                    theme.status_success.opacity(0.24)
                                } else {
                                    gpui::rgba(0xffffff08).into()
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.))
                                .font_weight(if is_today || completed {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if completed {
                                    theme.status_success
                                } else if is_today {
                                    theme.foreground
                                } else {
                                    theme.muted_foreground
                                })
                                .cursor_pointer()
                                .hover(move |st| st.bg(theme.secondary_hover))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_habit_today(hid, d, cx);
                                }))
                                .child(wd),
                        );
                    }

                    let mut heatmap = div().flex().flex_wrap().items_center().gap(px(3.));
                    for offset in (0..28).rev() {
                        let d = today - offset;
                        let is_today = offset == 0;
                        let completed = completed_days.contains(&d);
                        heatmap = heatmap.child(
                            div()
                                .w(px(8.))
                                .h(px(8.))
                                .rounded(px(2.5))
                                .when(is_today && !completed, |this| {
                                    this.border_1().border_color(theme.foreground.opacity(0.45))
                                })
                                .bg(if completed {
                                    theme.status_success
                                } else {
                                    gpui::rgba(0xffffff10).into()
                                }),
                        );
                    }

                    let mut strip = div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .pt(px(10.))
                        .border_t_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(week_row)
                                .child(heatmap),
                        );

                    if target > 1 {
                        let pct = ((progress_today.clamp(0, target) as f32) / (target as f32))
                            .clamp(0.0, 1.0);
                        strip = strip.child(
                            div()
                                .w_full()
                                .h(px(4.))
                                .rounded(px(999.))
                                .bg(gpui::rgba(0xffffff12))
                                .overflow_hidden()
                                .child(div().h_full().w(gpui::relative(pct)).rounded(px(999.)).bg(
                                    if done_today {
                                        theme.status_success
                                    } else {
                                        theme.status_info
                                    },
                                )),
                        );
                    }

                    Some(strip)
                };

                let dots = div();

                let pad = if app.habits_compact_mode {
                    px(10.)
                } else {
                    theme.metrics.pad_md
                };

                let right_controls = if target > 1 {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(button(
                            ("habit-dec", hid as usize),
                            "−",
                            ButtonVariant::Secondary,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.step_habit_progress(hid, today, -1, cx);
                            }),
                        ))
                        .child(
                            div()
                                .text_size(theme.metrics.text_xs)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(if habit.unit_label.is_empty() {
                                    format!("{progress_today}/{target}")
                                } else {
                                    format!("{progress_today}/{target} {}", habit.unit_label)
                                }),
                        )
                        .child(button(
                            ("habit-inc", hid as usize),
                            "+",
                            ButtonVariant::Secondary,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.step_habit_progress(hid, today, 1, cx);
                            }),
                        ))
                } else {
                    dots
                };

                let card = div()
                    .id(("habit-card", hid as usize))
                    .flex()
                    .flex_col()
                    .gap(if app.habits_compact_mode {
                        px(0.)
                    } else {
                        px(10.)
                    })
                    .p(pad)
                    .rounded(theme.radius_lg)
                    .bg(theme.card_fill())
                    .border_1()
                    .border_color(theme.border)
                    .cursor_pointer()
                    .hover(move |s| s.bg(theme.secondary_hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_edit_habit(hid, window, cx);
                    }))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.open_context_menu(
                                crate::app::ContextTarget::Habit(hid),
                                ev.position,
                                cx,
                            );
                        }),
                    )
                    .pressing(("habit-card", hid as usize), PRESS_SCALE_CARD, window, cx)
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(theme.metrics.gap_md)
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap(theme.metrics.gap_md)
                                    .child(
                                        div()
                                            .id(("habit-check", hid as usize))
                                            .w(px(24.))
                                            .h(px(24.))
                                            .flex_shrink_0()
                                            .rounded(px(999.))
                                            .border_1()
                                            .border_color(if done_today {
                                                theme.status_success
                                            } else {
                                                theme.muted_foreground.opacity(0.65)
                                            })
                                            .bg(if done_today {
                                                theme.status_success.opacity(0.25)
                                            } else {
                                                gpui::transparent_black()
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(move |st| {
                                                if done_today {
                                                    st
                                                } else {
                                                    st.border_color(theme.foreground.opacity(0.9))
                                                        .bg(gpui::rgba(0xffffff12))
                                                }
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                if target > 1 {
                                                    this.step_habit_progress(hid, today, 1, cx);
                                                } else {
                                                    this.toggle_habit_today(hid, today, cx);
                                                }
                                            }))
                                            .when(done_today, |this| {
                                                this.child(icon(
                                                    "icons/check.svg",
                                                    px(13.),
                                                    theme.status_success,
                                                ))
                                            }),
                                    )
                                    .child(if app.habits_compact_mode {
                                        div()
                                            .flex()
                                            .flex_1()
                                            .min_w_0()
                                            .items_center()
                                            .gap(theme.metrics.gap_sm)
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_size(theme.metrics.text_base)
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(if done_today {
                                                        theme.muted_foreground
                                                    } else {
                                                        theme.foreground
                                                    })
                                                    .child(habit.name),
                                            )
                                            .child(meta)
                                    } else {
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(
                                                div()
                                                    .text_size(theme.metrics.text_base)
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(if done_today {
                                                        theme.muted_foreground
                                                    } else {
                                                        theme.foreground
                                                    })
                                                    .child(habit.name),
                                            )
                                            .child(meta)
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_shrink_0()
                                    .items_center()
                                    .gap(px(10.))
                                    .when(app.habits_compact_mode, |this| {
                                        this.child(compact_week_row)
                                            .child(
                                                div()
                                                    .w(px(36.))
                                                    .flex()
                                                    .justify_end()
                                                    .text_size(theme.metrics.text_xs)
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rate_color)
                                                    .child(format!("{rate_30}%")),
                                            )
                                            .child(badge(
                                                format!("{streak}d"),
                                                if streak > 0 {
                                                    theme.status_warning
                                                } else {
                                                    theme.muted_foreground
                                                },
                                                cx,
                                            ))
                                    })
                                    .child(right_controls)
                                    .child(
                                        div()
                                            .id(("habit-more", hid as usize))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(26.))
                                            .h(px(26.))
                                            .rounded(theme.radius_sm)
                                            .text_size(px(14.))
                                            .text_color(theme.muted_foreground.opacity(0.55))
                                            .cursor_pointer()
                                            .hover(move |s| {
                                                s.bg(theme.secondary_hover)
                                                    .text_color(theme.foreground)
                                            })
                                            .on_click(cx.listener(
                                                move |this, ev: &gpui::ClickEvent, _, cx| {
                                                    cx.stop_propagation();
                                                    this.open_context_menu(
                                                        crate::app::ContextTarget::Habit(hid),
                                                        ev.position(),
                                                        cx,
                                                    );
                                                },
                                            ))
                                            .child("⋯"),
                                    ),
                            ),
                    )
                    .when_some(detail_strip, |this, strip| this.child(strip));

                sec_col = sec_col.child(card);
            }
            list = list.child(sec_col);
        }
    }

    div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_lg)
        .child(header)
        .child(list)
}

pub fn render_habits_overview(
    app: &TazkApp,
    _window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> gpui::AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let today = today_epoch_day();

    let total = app.habits.len();
    let done_today = app
        .habits
        .iter()
        .filter(|h| {
            let p = app
                .habit_logs
                .iter()
                .find(|l| l.habit_id == h.id && l.epoch_day == today)
                .map(|l| l.progress_count)
                .unwrap_or(0);
            p >= h.daily_target_count.max(1)
        })
        .count();
    let rate = (done_today * 100).checked_div(total).unwrap_or(0);
    let best_streak = app
        .habits
        .iter()
        .map(|h| {
            let days = completed_days_for_habit(h, &app.habit_logs);
            calculate_streak(h, &days, today)
        })
        .max()
        .unwrap_or(0);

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
                        .child(s.habit_overview),
                )
                .child(button(
                    "ho-close",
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
                .child(
                    glass_card(cx)
                        .flex_1()
                        .child(
                            div()
                                .text_size(theme.metrics.text_xs)
                                .text_color(theme.muted_foreground)
                                .child(s.tab_habits),
                        )
                        .child(
                            div()
                                .text_size(theme.metrics.text_2xl)
                                .font_weight(FontWeight::BOLD)
                                .child(total.to_string()),
                        ),
                )
                .child(
                    glass_card(cx)
                        .flex_1()
                        .child(
                            div()
                                .text_size(theme.metrics.text_xs)
                                .text_color(theme.muted_foreground)
                                .child(s.stats_habits_today),
                        )
                        .child(
                            div()
                                .text_size(theme.metrics.text_2xl)
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.status_success)
                                .child(format!("{rate}%")),
                        ),
                )
                .child(
                    glass_card(cx)
                        .flex_1()
                        .child(
                            div()
                                .text_size(theme.metrics.text_xs)
                                .text_color(theme.muted_foreground)
                                .child(s.habit_streak_days),
                        )
                        .child(
                            div()
                                .text_size(theme.metrics.text_2xl)
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.status_warning)
                                .child(best_streak.to_string()),
                        ),
                ),
        );

    modal_overlay(
        "habits-overview",
        px(500.),
        cx,
        cx.listener(|this, _, window, cx| {
            this.close_overlay(window, cx);
        }),
        body,
    )
}

pub fn render_habit_editor(
    app: &TazkApp,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> gpui::AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let draft = &app.habit_draft;
    let is_editing = draft.editing_id.is_some();
    let name_focused = app.habit_name_focus.is_focused(window);
    let unit_focused = app.habit_unit_focus.is_focused(window);
    let goal_focused = app.habit_goal_focus.is_focused(window);
    let edit_id = draft.editing_id;

    let section_row = div()
        .flex()
        .flex_wrap()
        .gap(theme.metrics.gap_xs)
        .child(icon_pill(
            "hsec-any",
            s.habit_section_anytime,
            draft.section == HabitSection::Anytime,
            cx,
            cx.listener(|this, _, _, cx| {
                this.habit_draft.section = HabitSection::Anytime;
                cx.notify();
            }),
        ))
        .child(icon_pill(
            "hsec-morn",
            s.habit_section_morning,
            draft.section == HabitSection::Morning,
            cx,
            cx.listener(|this, _, _, cx| {
                this.habit_draft.section = HabitSection::Morning;
                cx.notify();
            }),
        ))
        .child(icon_pill(
            "hsec-aft",
            s.habit_section_afternoon,
            draft.section == HabitSection::Afternoon,
            cx,
            cx.listener(|this, _, _, cx| {
                this.habit_draft.section = HabitSection::Afternoon;
                cx.notify();
            }),
        ))
        .child(icon_pill(
            "hsec-eve",
            s.habit_section_evening,
            draft.section == HabitSection::Evening,
            cx,
            cx.listener(|this, _, _, cx| {
                this.habit_draft.section = HabitSection::Evening;
                cx.notify();
            }),
        ));

    let freq_row = div()
        .flex()
        .items_center()
        .gap(theme.metrics.gap_xs)
        .child(icon_pill(
            "freq-daily",
            s.habit_freq_daily,
            draft.frequency_type == HabitFrequencyType::Daily,
            cx,
            cx.listener(|this, _, _, cx| {
                this.habit_draft.frequency_type = HabitFrequencyType::Daily;
                cx.notify();
            }),
        ))
        .child(icon_pill(
            "freq-days",
            s.habit_freq_days,
            draft.frequency_type == HabitFrequencyType::SpecificDays,
            cx,
            cx.listener(|this, _, _, cx| {
                this.habit_draft.frequency_type = HabitFrequencyType::SpecificDays;
                cx.notify();
            }),
        ))
        .child(icon_pill(
            "freq-xweek",
            s.habit_freq_x_week,
            draft.frequency_type == HabitFrequencyType::XPerWeek,
            cx,
            cx.listener(|this, _, _, cx| {
                this.habit_draft.frequency_type = HabitFrequencyType::XPerWeek;
                cx.notify();
            }),
        ));

    // Monday-first (0 = Mon .. 6 = Sun) to match `is_scheduled_on` in domain/streaks.rs.
    let mut days_row = div().flex().gap(theme.metrics.gap_xs);
    for (idx, lbl) in s.weekday_short_names.iter().enumerate() {
        let bit = 1 << idx;
        let selected = (draft.days_mask & bit) != 0;
        let short = lbl
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        days_row = days_row.child(icon_pill(
            ("hday", idx),
            short,
            selected,
            cx,
            cx.listener(move |this, _, _, cx| {
                this.habit_draft.days_mask ^= bit;
                cx.notify();
            }),
        ));
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_md)
        .child(
            div()
                .text_size(theme.metrics.text_xl)
                .font_weight(FontWeight::BOLD)
                .child(if is_editing {
                    s.habits_edit
                } else {
                    s.habits_new
                }),
        )
        .child(text_field(
            "habit-name-input",
            &draft.name,
            s.habit_name,
            &app.habit_name_focus,
            name_focused,
            window,
            cx,
            |this, ev, window, cx| {
                if ev.keystroke.key == "enter" {
                    this.save_habit_draft(window, cx);
                } else if apply_key_to_buffer(&mut this.habit_draft.name, &ev, cx) {
                    cx.notify();
                }
            },
        ))
        .child(section_row)
        .child(freq_row)
        .when(
            draft.frequency_type == HabitFrequencyType::SpecificDays,
            |this| this.child(days_row),
        )
        .when(
            draft.frequency_type == HabitFrequencyType::XPerWeek,
            |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme.metrics.gap_sm)
                        .child(button(
                            "habit-tgt-dec",
                            "−",
                            ButtonVariant::Secondary,
                            cx,
                            cx.listener(|this, _, _, cx| {
                                this.habit_draft.target_per_week =
                                    (this.habit_draft.target_per_week - 1).max(1);
                                cx.notify();
                            }),
                        ))
                        .child(
                            div()
                                .text_size(theme.metrics.text_base)
                                .font_weight(FontWeight::BOLD)
                                .child(format!(
                                    "{}x {}",
                                    draft.target_per_week, s.habit_per_week_long
                                )),
                        )
                        .child(button(
                            "habit-tgt-inc",
                            "+",
                            ButtonVariant::Secondary,
                            cx,
                            cx.listener(|this, _, _, cx| {
                                this.habit_draft.target_per_week =
                                    (this.habit_draft.target_per_week + 1).min(7);
                                cx.notify();
                            }),
                        )),
                )
            },
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(theme.metrics.gap_sm)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(theme.metrics.text_xs)
                                .text_color(theme.muted_foreground)
                                .child(s.habit_daily_target),
                        )
                        .child(button(
                            "hdaily-dec",
                            "−",
                            ButtonVariant::Secondary,
                            cx,
                            cx.listener(|this, _, _, cx| {
                                this.habit_draft.daily_target_count =
                                    (this.habit_draft.daily_target_count - 1).max(1);
                                cx.notify();
                            }),
                        ))
                        .child(
                            div()
                                .text_size(theme.metrics.text_sm)
                                .font_weight(FontWeight::BOLD)
                                .child(draft.daily_target_count.to_string()),
                        )
                        .child(button(
                            "hdaily-inc",
                            "+",
                            ButtonVariant::Secondary,
                            cx,
                            cx.listener(|this, _, _, cx| {
                                this.habit_draft.daily_target_count =
                                    (this.habit_draft.daily_target_count + 1).min(99);
                                cx.notify();
                            }),
                        )),
                )
                .child(div().flex_1().child(text_field(
                    "habit-unit-input",
                    &draft.unit_label,
                    s.habit_unit_label,
                    &app.habit_unit_focus,
                    unit_focused,
                    window,
                    cx,
                    |this, ev, _, cx| {
                        if apply_key_to_buffer(&mut this.habit_draft.unit_label, &ev, cx) {
                            cx.notify();
                        }
                    },
                )))
                .child(div().w(px(110.)).child(text_field(
                    "habit-goal-input",
                    &draft.goal_days_text,
                    s.habit_goal_days,
                    &app.habit_goal_focus,
                    goal_focused,
                    window,
                    cx,
                    |this, ev, _, cx| {
                        if apply_key_to_buffer(&mut this.habit_draft.goal_days_text, &ev, cx) {
                            cx.notify();
                        }
                    },
                ))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(theme.metrics.gap_sm)
                        .child(
                            div()
                                .text_size(theme.metrics.text_xs)
                                .text_color(theme.muted_foreground)
                                .child(s.field_due_time),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .id("habit-reminder-btn")
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .px(px(10.))
                                        .py(px(6.))
                                        .rounded(theme.radius)
                                        .bg(theme.secondary)
                                        .border_1()
                                        .border_color(if draft.reminder_time_minutes.is_some() {
                                            theme.primary
                                        } else {
                                            theme.border
                                        })
                                        .cursor_pointer()
                                        .hover(move |st| st.bg(theme.secondary_hover))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.habit_time_picker_open =
                                                !this.habit_time_picker_open;
                                            cx.notify();
                                        }))
                                        .child(icon(
                                            "icons/clock.svg",
                                            px(14.),
                                            if draft.reminder_time_minutes.is_some() {
                                                theme.primary
                                            } else {
                                                theme.muted_foreground
                                            },
                                        ))
                                        .child(
                                            div()
                                                .text_size(theme.metrics.text_sm)
                                                .text_color(
                                                    if draft.reminder_time_minutes.is_some() {
                                                        theme.foreground
                                                    } else {
                                                        theme.muted_foreground
                                                    },
                                                )
                                                .child(
                                                    draft
                                                        .reminder_time_minutes
                                                        .map(crate::ui::components::date_time_picker::format_time_minutes)
                                                        .unwrap_or_else(|| {
                                                            s.picker_none.to_string()
                                                        }),
                                                ),
                                        ),
                                )
                                .when(draft.reminder_time_minutes.is_some(), |this| {
                                    this.child(
                                        div()
                                            .id("habit-reminder-clear")
                                            .w(px(26.))
                                            .h(px(26.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded(theme.radius_sm)
                                            .cursor_pointer()
                                            .hover(move |st| st.bg(theme.secondary_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.habit_draft.reminder_time_minutes = None;
                                                cx.notify();
                                            }))
                                            .child(icon(
                                                "icons/x.svg",
                                                px(13.),
                                                theme.muted_foreground,
                                            )),
                                    )
                                }),
                        ),
                )
                .when(app.habit_time_picker_open, |this| {
                    this.child(
                        crate::ui::components::date_time_picker::render_time_picker_panel(
                            "habit-time",
                            draft.reminder_time_minutes,
                            app.prefs.language,
                            cx,
                            |this, new_time, cx| {
                                this.habit_draft.reminder_time_minutes = new_time;
                                cx.notify();
                            },
                        ),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .pt(theme.metrics.gap_sm)
                .child(div().when_some(edit_id, |this, id| {
                    this.child(button(
                        "btn-delete-habit",
                        s.btn_delete,
                        ButtonVariant::Danger,
                        cx,
                        cx.listener(move |this, _, window, cx| {
                            this.delete_habit(id, window, cx);
                        }),
                    ))
                }))
                .child(
                    div()
                        .flex()
                        .gap(theme.metrics.gap_sm)
                        .child(button(
                            "btn-cancel-habit",
                            s.btn_cancel,
                            ButtonVariant::Ghost,
                            cx,
                            cx.listener(|this, _, window, cx| {
                                this.close_overlay(window, cx);
                            }),
                        ))
                        .child(button(
                            "btn-save-habit",
                            s.btn_save,
                            ButtonVariant::Primary,
                            cx,
                            cx.listener(|this, _, window, cx| {
                                this.save_habit_draft(window, cx);
                            }),
                        )),
                ),
        );

    modal_overlay(
        "habit-editor",
        px(520.),
        cx,
        cx.listener(|this, _, window, cx| {
            this.close_overlay(window, cx);
        }),
        body,
    )
}
