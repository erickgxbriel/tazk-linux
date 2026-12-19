use chrono::{Datelike, NaiveDate};
use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, FontWeight, SharedString};

use crate::app::TazkApp;
use crate::domain::recurrence::{date_to_epoch_day, epoch_day_to_date, today_epoch_day};
use crate::i18n::{strings, Strings};
use crate::icons::icon;
use crate::model::TaskRecurrenceRule;
use crate::theme::ActiveTheme as _;
use crate::ui::components::button::{button, icon_pill, ButtonVariant};
use crate::ui::components::modal::modal_overlay;

pub const TIME_PRESETS: &[(i32, &str)] = &[
    (9 * 60, "09:00"),
    (12 * 60, "12:00"),
    (14 * 60, "14:00"),
    (18 * 60, "18:00"),
    (21 * 60, "21:00"),
];

const DEFAULT_PICKER_MINUTES: i32 = 9 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarCell {
    pub day: u32,
    pub epoch_day: i64,
}

/// Temporary editing state for the task date & time picker modal.
#[derive(Debug, Clone)]
pub struct DatePickerDraft {
    pub epoch_day: Option<i64>,
    pub time_minutes: Option<i32>,
    pub recurrence: TaskRecurrenceRule,
    pub display_year: i32,
    pub display_month: u32,
    pub time_expanded: bool,
}

impl DatePickerDraft {
    pub fn from_task(
        epoch_day: Option<i64>,
        time_minutes: Option<i32>,
        recurrence: TaskRecurrenceRule,
    ) -> Self {
        let base_date = epoch_day_to_date(epoch_day.unwrap_or_else(today_epoch_day));
        Self {
            epoch_day,
            time_minutes,
            recurrence,
            display_year: base_date.year(),
            display_month: base_date.month(),
            time_expanded: time_minutes.is_some(),
        }
    }
}

/// Returns the epoch day of the next Monday strictly after `today_epoch_day`.
pub fn next_monday_epoch_day(today_epoch_day: i64) -> i64 {
    let today = epoch_day_to_date(today_epoch_day);
    let days_from_monday = today.weekday().num_days_from_monday() as i64;
    let delta = 7 - days_from_monday;
    today_epoch_day + delta
}

/// Shifts `(year, month)` by `delta_months` safely (month is 1..=12).
pub fn shift_year_month(year: i32, month: u32, delta_months: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta_months;
    let new_year = total.div_euclid(12);
    let new_month = total.rem_euclid(12) as u32 + 1;
    (new_year, new_month)
}

/// Returns a Monday-first weekly grid of cells for `(year, month)`.
pub fn month_days_grid(year: i32, month: u32) -> Vec<Vec<Option<CalendarCell>>> {
    let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else {
        return Vec::new();
    };
    let (next_y, next_m) = shift_year_month(year, month, 1);
    let days_in_month = NaiveDate::from_ymd_opt(next_y, next_m, 1)
        .map(|d| (d - first).num_days() as u32)
        .unwrap_or(30);
    let leading = first.weekday().num_days_from_monday() as usize;
    let total_cells = leading + days_in_month as usize;
    let num_rows = total_cells.div_ceil(7);

    let mut rows = Vec::with_capacity(num_rows);
    for r in 0..num_rows {
        let mut row = Vec::with_capacity(7);
        for c in 0..7 {
            let idx = r * 7 + c;
            if idx < leading || idx >= leading + days_in_month as usize {
                row.push(None);
            } else {
                let day = (idx - leading + 1) as u32;
                let date = NaiveDate::from_ymd_opt(year, month, day).expect("valid day");
                row.push(Some(CalendarCell {
                    day,
                    epoch_day: date_to_epoch_day(date),
                }));
            }
        }
        rows.push(row);
    }
    rows
}

pub fn format_time_minutes(minutes: i32) -> String {
    let clamped = minutes.rem_euclid(24 * 60);
    format!("{:02}:{:02}", clamped / 60, clamped % 60)
}

/// Adjusts the hour component cyclically (`0..=23`), preserving minutes.
pub fn step_hour(current: Option<i32>, delta: i32) -> i32 {
    let base = current
        .unwrap_or(DEFAULT_PICKER_MINUTES)
        .rem_euclid(24 * 60);
    let hour = (base / 60 + delta).rem_euclid(24);
    let minute = base % 60;
    hour * 60 + minute
}

/// Adjusts the minute component cyclically (`0..=59`), preserving hour.
pub fn step_minute(current: Option<i32>, delta: i32) -> i32 {
    let base = current
        .unwrap_or(DEFAULT_PICKER_MINUTES)
        .rem_euclid(24 * 60);
    let hour = base / 60;
    let minute = (base % 60 + delta).rem_euclid(60);
    hour * 60 + minute
}

pub fn month_full_name(month: u32, s: &Strings) -> &'static str {
    let idx = (month.saturating_sub(1) as usize).min(11);
    s.month_names[idx]
}

pub fn month_short_name(month: u32, s: &Strings) -> &'static str {
    let idx = (month.saturating_sub(1) as usize).min(11);
    s.month_short_names[idx]
}

pub fn recurrence_label(rule: TaskRecurrenceRule, s: &Strings) -> &'static str {
    match rule {
        TaskRecurrenceRule::None => s.rec_none,
        TaskRecurrenceRule::Daily => s.rec_daily,
        TaskRecurrenceRule::Weekdays => s.rec_weekdays,
        TaskRecurrenceRule::Weekly => s.rec_weekly,
        TaskRecurrenceRule::Monthly => s.rec_monthly,
    }
}

pub fn format_short_date(epoch_day: i64, today_epoch: i64, s: &Strings) -> String {
    if epoch_day == today_epoch {
        return s.due_today.to_string();
    }
    if epoch_day == today_epoch + 1 {
        return s.picker_tomorrow.to_string();
    }
    let date = epoch_day_to_date(epoch_day);
    let today = epoch_day_to_date(today_epoch);
    let short_month = month_short_name(date.month(), s);
    if date.year() == today.year() {
        format!("{} {short_month}", date.day())
    } else {
        format!("{} {short_month} {}", date.day(), date.year())
    }
}

pub fn format_schedule_summary(
    epoch_day: Option<i64>,
    time_minutes: Option<i32>,
    recurrence: TaskRecurrenceRule,
    today_epoch: i64,
    s: &Strings,
) -> String {
    let Some(day) = epoch_day else {
        return match time_minutes {
            Some(m) => format_time_minutes(m),
            None => s.due_no_date.to_string(),
        };
    };
    let mut parts = vec![format_short_date(day, today_epoch, s)];
    if let Some(m) = time_minutes {
        parts.push(format_time_minutes(m));
    }
    if recurrence != TaskRecurrenceRule::None {
        parts.push(recurrence_label(recurrence, s).to_string());
    }
    parts.join(" · ")
}

/// Reusable visual time picker panel with presets and hour/minute steppers.
pub fn render_time_picker_panel(
    id_prefix: &'static str,
    selected_minutes: Option<i32>,
    language: crate::data::prefs::Language,
    cx: &mut Context<TazkApp>,
    on_change: impl Fn(&mut TazkApp, Option<i32>, &mut Context<TazkApp>) + Clone + 'static,
) -> AnyElement {
    let theme = *cx.theme();
    let s = strings(language);
    let current = selected_minutes.unwrap_or(DEFAULT_PICKER_MINUTES);
    let hour = current.rem_euclid(24 * 60) / 60;
    let minute = current.rem_euclid(24 * 60) % 60;

    let mut presets_row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme.metrics.gap_xs);
    for (idx, &(preset_mins, label)) in TIME_PRESETS.iter().enumerate() {
        let on_change = on_change.clone();
        presets_row = presets_row.child(icon_pill(
            (id_prefix, idx),
            label,
            selected_minutes == Some(preset_mins),
            cx,
            cx.listener(move |this, _, _, cx| {
                on_change(this, Some(preset_mins), cx);
            }),
        ));
    }

    let on_hour_dec = on_change.clone();
    let on_hour_inc = on_change.clone();
    let on_min_dec5 = on_change.clone();
    let on_min_inc5 = on_change.clone();
    let on_min_dec1 = on_change.clone();
    let on_min_inc1 = on_change.clone();
    let on_clear = on_change;

    let steppers = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(theme.metrics.gap_sm)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(stepper_btn(
                    (id_prefix, 100usize),
                    "−",
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        on_hour_dec(this, Some(step_hour(selected_minutes, -1)), cx);
                    }),
                ))
                .child(
                    div()
                        .w(px(38.))
                        .text_center()
                        .text_size(theme.metrics.text_lg)
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.foreground)
                        .child(format!("{hour:02}")),
                )
                .child(stepper_btn(
                    (id_prefix, 101usize),
                    "+",
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        on_hour_inc(this, Some(step_hour(selected_minutes, 1)), cx);
                    }),
                ))
                .child(
                    div()
                        .px(px(2.))
                        .text_size(theme.metrics.text_lg)
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.muted_foreground)
                        .child(":"),
                )
                .child(stepper_btn(
                    (id_prefix, 102usize),
                    "−5",
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        on_min_dec5(this, Some(step_minute(selected_minutes, -5)), cx);
                    }),
                ))
                .child(
                    div()
                        .w(px(38.))
                        .text_center()
                        .text_size(theme.metrics.text_lg)
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.foreground)
                        .child(format!("{minute:02}")),
                )
                .child(stepper_btn(
                    (id_prefix, 103usize),
                    "+5",
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        on_min_inc5(this, Some(step_minute(selected_minutes, 5)), cx);
                    }),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .pl(px(4.))
                        .child(stepper_btn(
                            (id_prefix, 104usize),
                            "−1",
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                on_min_dec1(this, Some(step_minute(selected_minutes, -1)), cx);
                            }),
                        ))
                        .child(stepper_btn(
                            (id_prefix, 105usize),
                            "+1",
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                on_min_inc1(this, Some(step_minute(selected_minutes, 1)), cx);
                            }),
                        )),
                ),
        )
        .when(selected_minutes.is_some(), |this| {
            this.child(button(
                (id_prefix, 106usize),
                s.picker_clear,
                ButtonVariant::Ghost,
                cx,
                cx.listener(move |this, _, _, cx| {
                    on_clear(this, None, cx);
                }),
            ))
        });

    div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_sm)
        .p(px(10.))
        .rounded(theme.radius)
        .bg(theme.secondary)
        .border_1()
        .border_color(theme.border)
        .child(presets_row)
        .child(steppers)
        .into_any_element()
}

fn stepper_btn(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    cx: &gpui::App,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let border = theme.border;
    let bg = theme.popover;
    let hover_bg = theme.secondary_hover;
    div()
        .id(id)
        .h(px(28.))
        .min_w(px(28.))
        .px(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.radius_sm)
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(theme.metrics.text_xs)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.foreground)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(label)
}

/// Modal Date & Time picker matching the Android `TaskDatePickerSheet` layout.
pub fn render_date_time_picker_modal(app: &TazkApp, cx: &mut Context<TazkApp>) -> AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let Some(picker) = app.date_picker.clone() else {
        return div().into_any_element();
    };

    let today = today_epoch_day();
    let today_date = epoch_day_to_date(today);
    let tomorrow = today + 1;
    let next_monday = next_monday_epoch_day(today);

    // Header: X | Date & time | Check
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .id("dp-cancel")
                .w(px(32.))
                .h(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(999.))
                .cursor_pointer()
                .hover(move |st| st.bg(theme.secondary_hover))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.date_picker = None;
                    cx.notify();
                }))
                .child(icon("icons/x.svg", px(16.), theme.muted_foreground)),
        )
        .child(
            div()
                .text_size(theme.metrics.text_base)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(s.picker_date_title),
        )
        .child(
            div()
                .id("dp-confirm")
                .w(px(32.))
                .h(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(999.))
                .bg(theme.primary)
                .cursor_pointer()
                .hover(move |st| st.bg(theme.primary_hover))
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(p) = this.date_picker.take() {
                        this.task_draft.due_date_epoch_day = p.epoch_day;
                        this.task_draft.due_time_minutes = p.time_minutes;
                        this.task_draft.recurrence_rule = p.recurrence;
                        cx.notify();
                    }
                }))
                .child(icon("icons/check.svg", px(16.), theme.primary_foreground)),
        );

    // Quick shortcut pills: Today | Tomorrow | Next Monday
    let quick_row = div()
        .flex()
        .gap(theme.metrics.gap_xs)
        .child(div().flex_1().child(quick_day_pill(
            "dp-today",
            s.due_today,
            picker.epoch_day == Some(today),
            cx,
            cx.listener(move |this, _, _, cx| {
                if let Some(p) = this.date_picker.as_mut() {
                    let d = epoch_day_to_date(today);
                    p.epoch_day = Some(today);
                    p.display_year = d.year();
                    p.display_month = d.month();
                    cx.notify();
                }
            }),
        )))
        .child(div().flex_1().child(quick_day_pill(
            "dp-tomorrow",
            s.picker_tomorrow,
            picker.epoch_day == Some(tomorrow),
            cx,
            cx.listener(move |this, _, _, cx| {
                if let Some(p) = this.date_picker.as_mut() {
                    let d = epoch_day_to_date(tomorrow);
                    p.epoch_day = Some(tomorrow);
                    p.display_year = d.year();
                    p.display_month = d.month();
                    cx.notify();
                }
            }),
        )))
        .child(div().flex_1().child(quick_day_pill(
            "dp-next-monday",
            s.picker_next_monday,
            picker.epoch_day == Some(next_monday),
            cx,
            cx.listener(move |this, _, _, cx| {
                if let Some(p) = this.date_picker.as_mut() {
                    let d = epoch_day_to_date(next_monday);
                    p.epoch_day = Some(next_monday);
                    p.display_year = d.year();
                    p.display_month = d.month();
                    cx.notify();
                }
            }),
        )));

    // Month header with < > navigation
    let month_label = if picker.display_year == today_date.year() {
        month_full_name(picker.display_month, &s).to_string()
    } else {
        format!(
            "{} {}",
            month_full_name(picker.display_month, &s),
            picker.display_year
        )
    };
    let month_header = div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(4.))
        .child(
            div()
                .text_size(theme.metrics.text_base)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(month_label),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .id("dp-prev-month")
                        .w(px(28.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(999.))
                        .cursor_pointer()
                        .hover(move |st| st.bg(theme.secondary_hover))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(p) = this.date_picker.as_mut() {
                                let (y, m) = shift_year_month(p.display_year, p.display_month, -1);
                                p.display_year = y;
                                p.display_month = m;
                                cx.notify();
                            }
                        }))
                        .child(icon(
                            "icons/chevron-left.svg",
                            px(16.),
                            theme.muted_foreground,
                        )),
                )
                .child(
                    div()
                        .id("dp-next-month")
                        .w(px(28.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(999.))
                        .cursor_pointer()
                        .hover(move |st| st.bg(theme.secondary_hover))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(p) = this.date_picker.as_mut() {
                                let (y, m) = shift_year_month(p.display_year, p.display_month, 1);
                                p.display_year = y;
                                p.display_month = m;
                                cx.notify();
                            }
                        }))
                        .child(icon(
                            "icons/chevron-right.svg",
                            px(16.),
                            theme.muted_foreground,
                        )),
                ),
        );

    // Weekday headers (Mon..Sun)
    let mut weekday_row = div().flex().w_full();
    for wd in s.weekday_short_names {
        weekday_row = weekday_row.child(
            div()
                .flex_1()
                .text_center()
                .text_size(theme.metrics.text_xs)
                .text_color(theme.muted_foreground)
                .child(wd),
        );
    }

    // Calendar grid
    let grid = month_days_grid(picker.display_year, picker.display_month);
    let mut grid_col = div().flex().flex_col().gap(px(2.));
    for (r_idx, row) in grid.into_iter().enumerate() {
        let mut row_div = div().flex().w_full();
        for (c_idx, cell) in row.into_iter().enumerate() {
            match cell {
                Some(cell) => {
                    let is_selected = picker.epoch_day == Some(cell.epoch_day);
                    let is_today = cell.epoch_day == today;
                    let is_past = cell.epoch_day < today;
                    let epoch = cell.epoch_day;
                    let text_color = if is_selected {
                        theme.primary_foreground
                    } else if is_past {
                        theme.muted_foreground
                    } else {
                        theme.foreground
                    };
                    let weight = if is_selected || is_today {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    };
                    let mut day_box = div()
                        .id(("dp-day", r_idx * 7 + c_idx))
                        .flex_1()
                        .h(px(34.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(999.))
                        .cursor_pointer()
                        .text_size(theme.metrics.text_sm)
                        .font_weight(weight)
                        .text_color(text_color)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(p) = this.date_picker.as_mut() {
                                p.epoch_day = Some(epoch);
                                cx.notify();
                            }
                        }))
                        .child(cell.day.to_string());
                    if is_selected {
                        day_box = day_box.bg(theme.primary);
                    } else {
                        day_box = day_box.hover(move |st| st.bg(theme.secondary_hover));
                        if is_today {
                            day_box = day_box.border_1().border_color(theme.primary);
                        }
                    }
                    row_div = row_div.child(day_box);
                }
                None => {
                    row_div = row_div.child(div().flex_1().h(px(34.)));
                }
            }
        }
        grid_col = grid_col.child(row_div);
    }

    // Time section inside the settings card
    let time_value = picker
        .time_minutes
        .map(format_time_minutes)
        .unwrap_or_else(|| s.picker_none.to_string());

    let time_row = div()
        .id("dp-time-toggle")
        .flex()
        .items_center()
        .justify_between()
        .px(px(12.))
        .py(px(10.))
        .rounded(theme.radius)
        .cursor_pointer()
        .hover(move |st| st.bg(theme.secondary_hover))
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(p) = this.date_picker.as_mut() {
                if p.epoch_day.is_none() {
                    p.epoch_day = Some(today);
                }
                p.time_expanded = !p.time_expanded;
                cx.notify();
            }
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon("icons/clock.svg", px(15.), theme.muted_foreground))
                .child(
                    div()
                        .text_size(theme.metrics.text_sm)
                        .text_color(theme.foreground)
                        .child(s.field_due_time),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(theme.metrics.text_sm)
                        .text_color(if picker.time_minutes.is_some() {
                            theme.foreground
                        } else {
                            theme.muted_foreground
                        })
                        .child(time_value),
                )
                .child(icon(
                    "icons/chevron-right.svg",
                    px(15.),
                    theme.muted_foreground,
                )),
        );

    let time_panel = if picker.time_expanded {
        Some(render_time_picker_panel(
            "dp-time",
            picker.time_minutes,
            app.prefs.language,
            cx,
            move |this, new_time, cx| {
                if let Some(p) = this.date_picker.as_mut() {
                    if new_time.is_some() && p.epoch_day.is_none() {
                        p.epoch_day = Some(today);
                    }
                    p.time_minutes = new_time;
                    cx.notify();
                }
            },
        ))
    } else {
        None
    };

    // Recurrence section inside the settings card
    let recurrence_rules = [
        TaskRecurrenceRule::None,
        TaskRecurrenceRule::Daily,
        TaskRecurrenceRule::Weekdays,
        TaskRecurrenceRule::Weekly,
        TaskRecurrenceRule::Monthly,
    ];
    let mut rec_pills = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme.metrics.gap_xs);
    for rule in recurrence_rules {
        rec_pills = rec_pills.child(icon_pill(
            ("dp-rec", rule as usize),
            recurrence_label(rule, &s),
            picker.recurrence == rule,
            cx,
            cx.listener(move |this, _, _, cx| {
                if let Some(p) = this.date_picker.as_mut() {
                    if rule != TaskRecurrenceRule::None && p.epoch_day.is_none() {
                        p.epoch_day = Some(today);
                    }
                    p.recurrence = rule;
                    cx.notify();
                }
            }),
        ));
    }

    let settings_card = div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(6.))
        .rounded(theme.radius_lg)
        .bg(theme.popover)
        .border_1()
        .border_color(theme.border)
        .child(time_row)
        .when_some(time_panel, |this, panel| this.child(panel))
        .child(div().h(px(1.)).mx(px(8.)).bg(theme.border))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .px(px(12.))
                .py(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(icon("icons/repeat.svg", px(15.), theme.muted_foreground))
                        .child(
                            div()
                                .text_size(theme.metrics.text_sm)
                                .text_color(theme.foreground)
                                .child(s.field_recurrence),
                        ),
                )
                .child(rec_pills),
        );

    let clear_btn = div()
        .id("dp-clear-all")
        .w_full()
        .py(px(10.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.radius)
        .cursor_pointer()
        .text_size(theme.metrics.text_sm)
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.danger)
        .hover(move |st| st.bg(theme.secondary_hover))
        .on_click(cx.listener(|this, _, _, cx| {
            this.task_draft.due_date_epoch_day = None;
            this.task_draft.due_time_minutes = None;
            this.task_draft.recurrence_rule = TaskRecurrenceRule::None;
            this.date_picker = None;
            cx.notify();
        }))
        .child(s.picker_clear);

    let body = div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_sm)
        .child(header)
        .child(quick_row)
        .child(month_header)
        .child(weekday_row)
        .child(grid_col)
        .child(settings_card)
        .child(clear_btn);

    modal_overlay(
        "date-time-picker-modal",
        px(400.),
        cx,
        cx.listener(|this, _, _, cx| {
            this.date_picker = None;
            cx.notify();
        }),
        body,
    )
}

fn quick_day_pill(
    id: &'static str,
    label: &'static str,
    selected: bool,
    cx: &gpui::App,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let bg = if selected {
        theme.primary
    } else {
        theme.secondary
    };
    let fg = if selected {
        theme.primary_foreground
    } else {
        theme.foreground
    };
    let hover_bg = if selected {
        theme.primary_hover
    } else {
        theme.secondary_hover
    };
    div()
        .id(id)
        .h(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.radius)
        .bg(bg)
        .border_1()
        .border_color(if selected {
            theme.primary
        } else {
            theme.border
        })
        .text_size(theme.metrics.text_xs)
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(fg)
        .cursor_pointer()
        .hover(move |st| st.bg(hover_bg))
        .on_click(on_click)
        .child(SharedString::from(label))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::prefs::Language;

    #[test]
    fn next_monday_always_advances_to_future_monday() {
        // 2026-12-14 is Monday; next Monday must be 2026-12-21 (+7)
        let mon = date_to_epoch_day(NaiveDate::from_ymd_opt(2026, 12, 14).unwrap());
        assert_eq!(
            epoch_day_to_date(next_monday_epoch_day(mon)),
            NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()
        );
        // 2026-12-19 is Saturday; next Monday is 2026-12-21 (+2)
        let sat = date_to_epoch_day(NaiveDate::from_ymd_opt(2026, 12, 19).unwrap());
        assert_eq!(
            epoch_day_to_date(next_monday_epoch_day(sat)),
            NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()
        );
        // 2026-12-20 is Sunday; next Monday is 2026-12-21 (+1)
        let sun = date_to_epoch_day(NaiveDate::from_ymd_opt(2026, 12, 20).unwrap());
        assert_eq!(
            epoch_day_to_date(next_monday_epoch_day(sun)),
            NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()
        );
    }

    #[test]
    fn month_days_grid_handles_leap_year_and_monday_start() {
        // Feb 2024 has 29 days and starts on Thursday (3 leading blanks).
        let grid = month_days_grid(2024, 2);
        let flat: Vec<u32> = grid
            .iter()
            .flatten()
            .filter_map(|c| c.map(|x| x.day))
            .collect();
        assert_eq!(flat.len(), 29);
        assert_eq!(flat.first(), Some(&1));
        assert_eq!(flat.last(), Some(&29));
        assert_eq!(grid[0][0], None);
        assert_eq!(grid[0][1], None);
        assert_eq!(grid[0][2], None);
        assert_eq!(grid[0][3].map(|c| c.day), Some(1));
    }

    #[test]
    fn shift_year_month_wraps_across_year_boundaries() {
        assert_eq!(shift_year_month(2026, 1, -1), (2025, 12));
        assert_eq!(shift_year_month(2026, 12, 1), (2027, 1));
    }

    #[test]
    fn step_hour_and_minute_wrap_cleanly() {
        assert_eq!(format_time_minutes(step_hour(Some(0), -1)), "23:00");
        assert_eq!(
            format_time_minutes(step_hour(Some(23 * 60 + 45), 1)),
            "00:45"
        );
        assert_eq!(format_time_minutes(step_minute(Some(9 * 60), -5)), "09:55");
        assert_eq!(
            format_time_minutes(step_minute(Some(9 * 60 + 58), 5)),
            "09:03"
        );
    }

    #[test]
    fn format_schedule_summary_uses_localized_labels() {
        let s = strings(Language::PtBr);
        let today = date_to_epoch_day(NaiveDate::from_ymd_opt(2026, 12, 19).unwrap());
        assert_eq!(
            format_schedule_summary(None, None, TaskRecurrenceRule::None, today, &s),
            "Sem data"
        );
        assert_eq!(
            format_schedule_summary(
                Some(today),
                Some(14 * 60 + 30),
                TaskRecurrenceRule::None,
                today,
                &s
            ),
            "Hoje · 14:30"
        );
        assert_eq!(
            format_schedule_summary(
                Some(today + 1),
                Some(9 * 60),
                TaskRecurrenceRule::Weekly,
                today,
                &s
            ),
            "Amanhã · 09:00 · Semanal"
        );
    }
}
