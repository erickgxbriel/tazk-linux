use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, Window};

use crate::app::{Overlay, TaskFilter, TazkApp};
use crate::domain::recurrence::{epoch_day_to_date, today_epoch_day};
use crate::domain::smart_lists::matches_smart_filter;
use crate::i18n::strings;
use crate::icons::icon;
use crate::model::{SmartFilterDueWindow, TaskPriority, TaskRecurrenceRule};
use crate::theme::ActiveTheme as _;
use crate::ui::components::badge::badge;
use crate::ui::components::button::{button, icon_pill, ButtonVariant};
use crate::ui::components::card::glass_card;
use crate::ui::components::modal::modal_overlay;
use crate::ui::components::text_field::{apply_key_to_buffer, text_field};
use crate::ui::components::toggle::toggle_row;
use crate::ui::motion::{Pressing as _, PRESS_SCALE_CARD};

pub fn render_tasks(
    app: &TazkApp,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> impl IntoElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let today = today_epoch_day();

    let overdue_count = app
        .tasks
        .iter()
        .filter(|t| !t.is_completed && t.due_date_epoch_day.is_some_and(|d| d < today))
        .count();

    let filtered: Vec<_> = app
        .tasks
        .iter()
        .filter(|t| match app.task_filter {
            TaskFilter::Inbox => !t.is_completed,
            TaskFilter::Today => {
                !t.is_completed && t.due_date_epoch_day.is_some_and(|d| d <= today)
            }
            TaskFilter::Completed => t.is_completed,
            TaskFilter::Smart(id) => app
                .smart_filters
                .iter()
                .find(|sf| sf.id == id)
                .is_some_and(|sf| matches_smart_filter(t, sf, today)),
        })
        .cloned()
        .collect();

    let visible_ids: Vec<i64> = filtered.iter().map(|t| t.id).collect();

    let mut filter_bar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme.metrics.gap_xs)
        .child(icon_pill(
            "filter-inbox",
            s.filter_inbox,
            app.task_filter == TaskFilter::Inbox,
            cx,
            cx.listener(|this, _, _, cx| {
                this.set_task_filter(TaskFilter::Inbox, cx);
            }),
        ))
        .child(icon_pill(
            "filter-today",
            s.filter_today,
            app.task_filter == TaskFilter::Today,
            cx,
            cx.listener(|this, _, _, cx| {
                this.set_task_filter(TaskFilter::Today, cx);
            }),
        ))
        .child(icon_pill(
            "filter-completed",
            s.filter_completed,
            app.task_filter == TaskFilter::Completed,
            cx,
            cx.listener(|this, _, _, cx| {
                this.set_task_filter(TaskFilter::Completed, cx);
            }),
        ));

    for sf in &app.smart_filters {
        let sf_id = sf.id;
        let is_active = app.task_filter == TaskFilter::Smart(sf_id);
        filter_bar = filter_bar.child(
            div()
                .flex()
                .items_center()
                .gap(px(2.))
                .child(icon_pill(
                    ("filter-smart", sf_id as usize),
                    sf.name.clone(),
                    is_active,
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        this.set_task_filter(TaskFilter::Smart(sf_id), cx);
                    }),
                ))
                .when(is_active, |this| {
                    this.child(
                        div()
                            .id(("filter-smart-del", sf_id as usize))
                            .p(px(4.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(move |st| st.bg(theme.danger.opacity(0.45)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.delete_smart_filter(sf_id, cx);
                            }))
                            .child(icon("icons/x.svg", px(12.), theme.muted_foreground)),
                    )
                }),
        );
    }

    filter_bar = filter_bar.child(button(
        "btn-new-smart",
        format!("+ {}", s.smart_list_new),
        ButtonVariant::Ghost,
        cx,
        cx.listener(|this, _, window, cx| {
            this.open_overlay(Overlay::SmartFilterEditor, window, cx);
        }),
    ));

    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(theme.metrics.gap_md)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(theme.metrics.text_2xl)
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.foreground)
                        .child(s.tab_tasks),
                )
                .child(filter_bar),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(theme.metrics.gap_sm)
                .when(overdue_count > 0, |this| {
                    this.child(button(
                        "btn-postpone",
                        format!("{} ({overdue_count})", s.postpone_overdue),
                        ButtonVariant::Glass,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.postpone_overdue(cx);
                        }),
                    ))
                })
                .child(button(
                    "btn-new-task",
                    format!("+ {}", s.new_task),
                    ButtonVariant::Primary,
                    cx,
                    cx.listener(|this, _, window, cx| {
                        this.open_new_task(window, cx);
                    }),
                )),
        );

    let mut list = div().flex().flex_col().gap(theme.metrics.gap_sm);
    if filtered.is_empty() {
        let (title, sub) = match app.task_filter {
            TaskFilter::Inbox => (s.empty_inbox_title, s.empty_inbox_sub),
            TaskFilter::Today => (s.empty_today_title, s.empty_today_sub),
            TaskFilter::Completed | TaskFilter::Smart(_) => (s.empty_completed_title, ""),
        };
        list = list.child(
            glass_card(cx)
                .items_center()
                .justify_center()
                .py(px(40.))
                .gap(px(6.))
                .child(
                    div()
                        .text_size(theme.metrics.text_lg)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(title),
                )
                .when(!sub.is_empty(), |this| {
                    this.child(
                        div()
                            .text_size(theme.metrics.text_sm)
                            .text_color(theme.muted_foreground)
                            .child(sub),
                    )
                }),
        );
    } else {
        for task in filtered {
            let task_id = task.id;
            let completed = task.is_completed;
            let task_subtasks: Vec<_> = app
                .subtasks
                .iter()
                .filter(|st| st.task_id == task_id)
                .cloned()
                .collect();
            let st_total = task_subtasks.len();
            let st_done = task_subtasks.iter().filter(|st| st.is_completed).count();

            let priority_color = match task.priority {
                TaskPriority::High => Some(theme.status_error),
                TaskPriority::Medium => Some(theme.status_warning),
                TaskPriority::Low => Some(theme.status_info),
                TaskPriority::None => None,
            };

            let due_label = task.due_date_epoch_day.map(|d| {
                let date = epoch_day_to_date(d).format("%d/%m").to_string();
                match task.due_time_minutes {
                    Some(m) => format!("{date} {:02}:{:02}", m / 60, m % 60),
                    None => date,
                }
            });

            let is_overdue = !completed && task.due_date_epoch_day.is_some_and(|d| d < today);
            let reminders_count = task.parsed_reminder_offsets().len();

            let checkbox = div()
                .id(("task-check", task_id as usize))
                .w(px(20.))
                .h(px(20.))
                .rounded(px(999.))
                .border_1()
                .border_color(if completed {
                    theme.status_success
                } else {
                    priority_color.unwrap_or(theme.muted_foreground.opacity(0.65))
                })
                .bg(if completed {
                    theme.status_success.opacity(0.25)
                } else {
                    gpui::transparent_black()
                })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |st| {
                    if completed {
                        st
                    } else {
                        st.border_color(theme.foreground.opacity(0.9))
                            .bg(gpui::rgba(0xffffff12))
                    }
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_task_completed(task_id, !completed, cx);
                }))
                .when(completed, |this| {
                    this.child(icon("icons/check.svg", px(12.), theme.status_success))
                });

            let mut meta = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(theme.metrics.gap_xs);
            if let Some(due) = due_label {
                let color = if is_overdue {
                    theme.status_error
                } else {
                    theme.muted_foreground
                };
                meta = meta.child(badge(due, color, cx));
            }
            if let Some(dur) = task.duration_minutes {
                meta = meta.child(badge(format!("{dur}m"), theme.status_info, cx));
            }
            if let Some(est) = task.estimated_pomodoros {
                meta = meta.child(badge(
                    format!("{}/{est} ⏱", task.completed_pomodoros),
                    theme.status_warning,
                    cx,
                ));
            }
            if reminders_count > 0 {
                meta = meta.child(badge(
                    format!("{reminders_count} 🔔"),
                    theme.muted_foreground,
                    cx,
                ));
            }
            if let Some(pc) = priority_color {
                let plabel = match task.priority {
                    TaskPriority::High => s.priority_high,
                    TaskPriority::Medium => s.priority_medium,
                    TaskPriority::Low => s.priority_low,
                    TaskPriority::None => s.priority_none,
                };
                meta = meta.child(badge(plabel, pc, cx));
            }
            if !task.tags.trim().is_empty() {
                for tag in task
                    .tags
                    .split(',')
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                {
                    meta = meta.child(badge(format!("#{tag}"), theme.muted_foreground, cx));
                }
            }
            if st_total > 0 {
                meta = meta.child(badge(
                    format!("{st_done}/{st_total}"),
                    theme.status_info,
                    cx,
                ));
            }
            if task.recurrence_rule != TaskRecurrenceRule::None {
                let rlabel = match task.recurrence_rule {
                    TaskRecurrenceRule::Daily => s.rec_daily,
                    TaskRecurrenceRule::Weekdays => s.rec_weekdays,
                    TaskRecurrenceRule::Weekly => s.rec_weekly,
                    TaskRecurrenceRule::Monthly => s.rec_monthly,
                    TaskRecurrenceRule::None => "",
                };
                meta = meta.child(badge(rlabel, theme.muted_foreground, cx));
            }

            let ids_up = visible_ids.clone();
            let ids_down = visible_ids.clone();

            let subtasks_list = if task_subtasks.is_empty() {
                None
            } else {
                let mut col = div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .pt(px(6.))
                    .border_t_1()
                    .border_color(theme.border);
                for st in task_subtasks {
                    let st_id = st.id;
                    let is_done = st.is_completed;
                    col = col.child(
                        div()
                            .id(("card-st", st_id as usize))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .py(px(2.))
                            .cursor_pointer()
                            .hover(move |s| s.opacity(0.88))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_subtask_completed(st_id, !is_done, cx);
                            }))
                            .child(
                                div()
                                    .w(px(14.))
                                    .h(px(14.))
                                    .flex_shrink_0()
                                    .rounded(px(999.))
                                    .border_1()
                                    .border_color(if is_done {
                                        theme.status_success
                                    } else {
                                        theme.muted_foreground.opacity(0.65)
                                    })
                                    .bg(if is_done {
                                        theme.status_success.opacity(0.25)
                                    } else {
                                        gpui::transparent_black()
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(is_done, |this| {
                                        this.child(icon(
                                            "icons/check.svg",
                                            px(9.),
                                            theme.status_success,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(theme.metrics.text_xs)
                                    .text_color(if is_done {
                                        theme.muted_foreground
                                    } else {
                                        theme.foreground.opacity(0.88)
                                    })
                                    .when(is_done, |this| this.line_through())
                                    .child(st.title),
                            ),
                    );
                }
                Some(col)
            };

            let card = div()
                .id(("task-card", task_id as usize))
                .flex()
                .items_start()
                .justify_between()
                .gap(theme.metrics.gap_md)
                .p(theme.metrics.pad_md)
                .rounded(theme.radius_lg)
                .bg(theme.card_fill())
                .border_1()
                .border_color(theme.border)
                .cursor_pointer()
                .hover(move |s| s.bg(theme.secondary_hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_edit_task(task_id, window, cx);
                }))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.open_context_menu(
                            crate::app::ContextTarget::Task(task_id),
                            ev.position,
                            cx,
                        );
                    }),
                )
                .pressing(
                    ("task-card", task_id as usize),
                    PRESS_SCALE_CARD,
                    window,
                    cx,
                )
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(theme.metrics.gap_md)
                        .flex_1()
                        .child(div().pt(px(2.)).child(checkbox))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .flex_1()
                                .child(
                                    div()
                                        .text_size(theme.metrics.text_base)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if completed {
                                            theme.muted_foreground
                                        } else {
                                            theme.foreground
                                        })
                                        .when(completed, |this| this.line_through())
                                        .child(task.title),
                                )
                                .when(!task.notes.is_empty(), |this| {
                                    this.child(
                                        div()
                                            .text_size(theme.metrics.text_xs)
                                            .text_color(theme.muted_foreground)
                                            .child(task.notes),
                                    )
                                })
                                .child(meta)
                                .when_some(subtasks_list, |this, list| this.child(list)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .when(!completed, |this| {
                            this.child(
                                div()
                                    .id(("task-up", task_id as usize))
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(theme.radius_sm)
                                    .text_size(px(11.))
                                    .text_color(theme.muted_foreground)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.secondary_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.reorder_task_by_delta(task_id, &ids_up, -1, cx);
                                    }))
                                    .child("↑"),
                            )
                            .child(
                                div()
                                    .id(("task-down", task_id as usize))
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(theme.radius_sm)
                                    .text_size(px(11.))
                                    .text_color(theme.muted_foreground)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.secondary_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.reorder_task_by_delta(task_id, &ids_down, 1, cx);
                                    }))
                                    .child("↓"),
                            )
                            .child(
                                div()
                                    .id(("task-focus", task_id as usize))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(28.))
                                    .h(px(28.))
                                    .rounded(theme.radius_sm)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.secondary_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.start_focus_from_task(task_id, cx);
                                    }))
                                    .child(icon(
                                        "icons/clock.svg",
                                        px(15.),
                                        theme.muted_foreground,
                                    )),
                            )
                        })
                        .child(
                            div()
                                .id(("task-more", task_id as usize))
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
                                    s.bg(theme.secondary_hover).text_color(theme.foreground)
                                })
                                .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.open_context_menu(
                                        crate::app::ContextTarget::Task(task_id),
                                        ev.position(),
                                        cx,
                                    );
                                }))
                                .child("⋯"),
                        ),
                );

            list = list.child(card);
        }
    }

    div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_lg)
        .child(header)
        .child(list)
}

pub fn render_task_editor(
    app: &TazkApp,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> gpui::AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let draft = &app.task_draft;
    let is_editing = draft.editing_id.is_some();

    let title_focused = app.task_title_focus.is_focused(window);
    let notes_focused = app.task_notes_focus.is_focused(window);
    let tags_focused = app.task_tags_focus.is_focused(window);
    let dur_focused = app.task_duration_focus.is_focused(window);
    let pomo_focused = app.task_pomo_focus.is_focused(window);
    let rem_focused = app.task_reminders_focus.is_focused(window);
    let sub_focused = app.subtask_focus.is_focused(window);

    let priority_row = div()
        .flex()
        .items_center()
        .gap(theme.metrics.gap_xs)
        .child(icon_pill(
            "prio-none",
            s.priority_none,
            draft.priority == TaskPriority::None,
            cx,
            cx.listener(|this, _, _, cx| {
                this.task_draft.priority = TaskPriority::None;
                cx.notify();
            }),
        ))
        .child(icon_pill(
            "prio-low",
            s.priority_low,
            draft.priority == TaskPriority::Low,
            cx,
            cx.listener(|this, _, _, cx| {
                this.task_draft.priority = TaskPriority::Low;
                cx.notify();
            }),
        ))
        .child(icon_pill(
            "prio-med",
            s.priority_medium,
            draft.priority == TaskPriority::Medium,
            cx,
            cx.listener(|this, _, _, cx| {
                this.task_draft.priority = TaskPriority::Medium;
                cx.notify();
            }),
        ))
        .child(icon_pill(
            "prio-high",
            s.priority_high,
            draft.priority == TaskPriority::High,
            cx,
            cx.listener(|this, _, _, cx| {
                this.task_draft.priority = TaskPriority::High;
                cx.notify();
            }),
        ));

    let recurrence_rules = [
        (TaskRecurrenceRule::None, s.rec_none),
        (TaskRecurrenceRule::Daily, s.rec_daily),
        (TaskRecurrenceRule::Weekdays, s.rec_weekdays),
        (TaskRecurrenceRule::Weekly, s.rec_weekly),
        (TaskRecurrenceRule::Monthly, s.rec_monthly),
    ];
    let mut rec_row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme.metrics.gap_xs);
    for (rule, label) in recurrence_rules {
        rec_row = rec_row.child(icon_pill(
            ("rec", rule as usize),
            label,
            draft.recurrence_rule == rule,
            cx,
            cx.listener(move |this, _, _, cx| {
                this.task_draft.recurrence_rule = rule;
                cx.notify();
            }),
        ));
    }

    let mut subtasks_col = div().flex().flex_col().gap(px(4.));
    for (idx, st) in draft.subtasks.iter().enumerate() {
        let done = st.is_completed;
        subtasks_col = subtasks_col.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(8.))
                .py(px(4.))
                .rounded(theme.radius_sm)
                .bg(theme.secondary)
                .child(
                    div()
                        .id(("st-toggle", idx))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(item) = this.task_draft.subtasks.get_mut(idx) {
                                item.is_completed = !item.is_completed;
                                cx.notify();
                            }
                        }))
                        .child(if done {
                            icon("icons/circle-check.svg", px(14.), theme.status_success)
                        } else {
                            icon("icons/plus.svg", px(13.), theme.muted_foreground)
                        })
                        .child(
                            div()
                                .text_size(theme.metrics.text_sm)
                                .when(done, |this| {
                                    this.line_through().text_color(theme.muted_foreground)
                                })
                                .child(st.title.clone()),
                        ),
                )
                .child(
                    div()
                        .id(("st-rm", idx))
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(24.))
                        .h(px(24.))
                        .rounded(theme.radius_sm)
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.secondary_hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if idx < this.task_draft.subtasks.len() {
                                this.task_draft.subtasks.remove(idx);
                                cx.notify();
                            }
                        }))
                        .child(icon("icons/x.svg", px(13.), theme.muted_foreground)),
                ),
        );
    }

    let edit_id = draft.editing_id;

    let body = div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_md)
        .child(
            div()
                .text_size(theme.metrics.text_xl)
                .font_weight(FontWeight::BOLD)
                .child(if is_editing { s.edit_task } else { s.new_task }),
        )
        .child(label_field(
            s.field_title,
            text_field(
                "task-title-input",
                &draft.title,
                s.field_title,
                &app.task_title_focus,
                title_focused,
                window,
                cx,
                |this, ev, window, cx| {
                    if ev.keystroke.key == "enter" {
                        this.save_task_draft(window, cx);
                    } else if apply_key_to_buffer(&mut this.task_draft.title, &ev, cx) {
                        cx.notify();
                    }
                },
            ),
            cx,
        ))
        .child(label_field(
            s.field_notes,
            text_field(
                "task-notes-input",
                &draft.notes,
                s.field_notes,
                &app.task_notes_focus,
                notes_focused,
                window,
                cx,
                |this, ev, _, cx| {
                    if apply_key_to_buffer(&mut this.task_draft.notes, &ev, cx) {
                        cx.notify();
                    }
                },
            ),
            cx,
        ))
        .child(label_field(
            s.field_tags,
            text_field(
                "task-tags-input",
                &draft.tags,
                s.field_tags,
                &app.task_tags_focus,
                tags_focused,
                window,
                cx,
                |this, ev, _, cx| {
                    if apply_key_to_buffer(&mut this.task_draft.tags, &ev, cx) {
                        cx.notify();
                    }
                },
            ),
            cx,
        ))
        .child(label_field(s.field_priority, priority_row, cx))
        .child(label_field(
            s.picker_date_title,
            {
                let today = today_epoch_day();
                let has_schedule = draft.due_date_epoch_day.is_some()
                    || draft.due_time_minutes.is_some()
                    || draft.recurrence_rule != TaskRecurrenceRule::None;
                let summary =
                    crate::ui::components::date_time_picker::format_schedule_summary(
                        draft.due_date_epoch_day,
                        draft.due_time_minutes,
                        draft.recurrence_rule,
                        today,
                        &s,
                    );
                div()
                    .flex()
                    .items_center()
                    .gap(theme.metrics.gap_xs)
                    .child(
                        div()
                            .id("task-schedule-btn")
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(12.))
                            .py(px(8.))
                            .rounded(theme.radius)
                            .bg(theme.secondary)
                            .border_1()
                            .border_color(if has_schedule {
                                theme.primary
                            } else {
                                theme.border
                            })
                            .cursor_pointer()
                            .hover(move |st| st.bg(theme.secondary_hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.date_picker = Some(
                                    crate::ui::components::date_time_picker::DatePickerDraft::from_task(
                                        this.task_draft.due_date_epoch_day,
                                        this.task_draft.due_time_minutes,
                                        this.task_draft.recurrence_rule,
                                    ),
                                );
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(icon(
                                        "icons/calendar.svg",
                                        px(14.),
                                        if has_schedule {
                                            theme.primary
                                        } else {
                                            theme.muted_foreground
                                        },
                                    ))
                                    .child(
                                        div()
                                            .text_size(theme.metrics.text_sm)
                                            .text_color(if has_schedule {
                                                theme.foreground
                                            } else {
                                                theme.muted_foreground
                                            })
                                            .child(summary),
                                    ),
                            )
                            .child(icon(
                                "icons/chevron-right.svg",
                                px(14.),
                                theme.muted_foreground,
                            )),
                    )
                    .when(has_schedule, |this| {
                        this.child(
                            div()
                                .id("task-schedule-clear")
                                .w(px(32.))
                                .h(px(32.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(theme.radius)
                                .cursor_pointer()
                                .hover(move |st| st.bg(theme.secondary_hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.task_draft.due_date_epoch_day = None;
                                    this.task_draft.due_time_minutes = None;
                                    this.task_draft.recurrence_rule = TaskRecurrenceRule::None;
                                    cx.notify();
                                }))
                                .child(icon("icons/x.svg", px(14.), theme.muted_foreground)),
                        )
                    })
            },
            cx,
        ))
        .child(
            div()
                .flex()
                .gap(theme.metrics.gap_sm)
                .child(div().flex_1().child(label_field(
                    s.field_duration,
                    text_field(
                        "task-duration-input",
                        &draft.duration_text,
                        "60",
                        &app.task_duration_focus,
                        dur_focused,
                        window,
                        cx,
                        |this, ev, _, cx| {
                            if apply_key_to_buffer(&mut this.task_draft.duration_text, &ev, cx) {
                                cx.notify();
                            }
                        },
                    ),
                    cx,
                )))
                .child(div().flex_1().child(label_field(
                    s.field_pomodoros,
                    text_field(
                        "task-pomo-input",
                        &draft.estimated_pomodoros_text,
                        "2",
                        &app.task_pomo_focus,
                        pomo_focused,
                        window,
                        cx,
                        |this, ev, _, cx| {
                            if apply_key_to_buffer(
                                &mut this.task_draft.estimated_pomodoros_text,
                                &ev,
                                cx,
                            ) {
                                cx.notify();
                            }
                        },
                    ),
                    cx,
                ))),
        )
        .child(label_field(
            s.field_reminders,
            text_field(
                "task-reminders-input",
                &draft.reminder_offsets_text,
                "15,5",
                &app.task_reminders_focus,
                rem_focused,
                window,
                cx,
                |this, ev, _, cx| {
                    if apply_key_to_buffer(&mut this.task_draft.reminder_offsets_text, &ev, cx) {
                        cx.notify();
                    }
                },
            ),
            cx,
        ))
        .child(label_field(s.field_recurrence, rec_row, cx))
        .child(toggle_row(
            "task-alarm-toggle",
            s.field_alarm,
            draft.is_alarm,
            false,
            cx,
            cx.listener(|this, _, _, cx| {
                this.task_draft.is_alarm = !this.task_draft.is_alarm;
                cx.notify();
            }),
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(theme.metrics.text_xs)
                        .text_color(theme.muted_foreground)
                        .child(s.subtasks_title),
                )
                .child(subtasks_col)
                .child(
                    div()
                        .flex()
                        .gap(theme.metrics.gap_xs)
                        .child(div().flex_1().child(text_field(
                            "subtask-input",
                            &draft.new_subtask_title,
                            s.subtask_placeholder,
                            &app.subtask_focus,
                            sub_focused,
                            window,
                            cx,
                            |this, ev, _, cx| {
                                if ev.keystroke.key == "enter" {
                                    this.add_draft_subtask(cx);
                                } else if apply_key_to_buffer(
                                    &mut this.task_draft.new_subtask_title,
                                    &ev,
                                    cx,
                                ) {
                                    cx.notify();
                                }
                            },
                        )))
                        .child(button(
                            "btn-add-subtask",
                            s.add_subtask,
                            ButtonVariant::Secondary,
                            cx,
                            cx.listener(|this, _, _, cx| {
                                this.add_draft_subtask(cx);
                            }),
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .pt(theme.metrics.gap_sm)
                .child(
                    div()
                        .flex()
                        .gap(theme.metrics.gap_xs)
                        .when_some(edit_id, |this, id| {
                            this.child(button(
                                "btn-delete-task",
                                s.btn_delete,
                                ButtonVariant::Danger,
                                cx,
                                cx.listener(move |this, _, window, cx| {
                                    this.delete_task(id, window, cx);
                                }),
                            ))
                            .child(button(
                                "btn-task-to-note",
                                s.task_to_note,
                                ButtonVariant::Glass,
                                cx,
                                cx.listener(move |this, _, window, cx| {
                                    this.convert_task_to_note(id, window, cx);
                                }),
                            ))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .gap(theme.metrics.gap_sm)
                        .child(button(
                            "btn-cancel-task",
                            s.btn_cancel,
                            ButtonVariant::Ghost,
                            cx,
                            cx.listener(|this, _, window, cx| {
                                this.close_overlay(window, cx);
                            }),
                        ))
                        .child(button(
                            "btn-save-task",
                            s.btn_save,
                            ButtonVariant::Primary,
                            cx,
                            cx.listener(|this, _, window, cx| {
                                this.save_task_draft(window, cx);
                            }),
                        )),
                ),
        );

    modal_overlay(
        "task-editor",
        px(560.),
        cx,
        cx.listener(|this, _, window, cx| {
            this.close_overlay(window, cx);
        }),
        body,
    )
}

pub fn render_smart_filter_editor(
    app: &TazkApp,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> gpui::AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let draft = &app.smart_filter_draft;
    let name_focused = app.sf_name_focus.is_focused(window);
    let tag_focused = app.sf_tag_focus.is_focused(window);

    let due_options = [
        (SmartFilterDueWindow::Any, s.due_any),
        (SmartFilterDueWindow::Overdue, s.due_overdue),
        (SmartFilterDueWindow::Today, s.due_today),
        (SmartFilterDueWindow::Upcoming, s.due_upcoming),
        (SmartFilterDueWindow::NoDate, s.due_no_date),
    ];
    let mut due_row = div().flex().flex_wrap().gap(theme.metrics.gap_xs);
    for (w, lbl) in due_options {
        due_row = due_row.child(icon_pill(
            ("sf-due", w as usize),
            lbl,
            draft.due_window == w,
            cx,
            cx.listener(move |this, _, _, cx| {
                this.smart_filter_draft.due_window = w;
                cx.notify();
            }),
        ));
    }

    let prio_row = div()
        .flex()
        .flex_wrap()
        .gap(theme.metrics.gap_xs)
        .child(icon_pill(
            "sf-p-any",
            s.due_any,
            draft.priority_level.is_none(),
            cx,
            cx.listener(|this, _, _, cx| {
                this.smart_filter_draft.priority_level = None;
                cx.notify();
            }),
        ))
        .child(icon_pill(
            "sf-p-1",
            s.priority_low,
            draft.priority_level == Some(1),
            cx,
            cx.listener(|this, _, _, cx| {
                this.smart_filter_draft.priority_level = Some(1);
                cx.notify();
            }),
        ))
        .child(icon_pill(
            "sf-p-2",
            s.priority_medium,
            draft.priority_level == Some(2),
            cx,
            cx.listener(|this, _, _, cx| {
                this.smart_filter_draft.priority_level = Some(2);
                cx.notify();
            }),
        ))
        .child(icon_pill(
            "sf-p-3",
            s.priority_high,
            draft.priority_level == Some(3),
            cx,
            cx.listener(|this, _, _, cx| {
                this.smart_filter_draft.priority_level = Some(3);
                cx.notify();
            }),
        ));

    let body = div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_md)
        .child(
            div()
                .text_size(theme.metrics.text_xl)
                .font_weight(FontWeight::BOLD)
                .child(s.smart_list_new),
        )
        .child(label_field(
            s.field_title,
            text_field(
                "sf-name-input",
                &draft.name,
                s.smart_list_new,
                &app.sf_name_focus,
                name_focused,
                window,
                cx,
                |this, ev, window, cx| {
                    if ev.keystroke.key == "enter" {
                        this.save_smart_filter_draft(window, cx);
                    } else if apply_key_to_buffer(&mut this.smart_filter_draft.name, &ev, cx) {
                        cx.notify();
                    }
                },
            ),
            cx,
        ))
        .child(label_field(
            s.field_tags,
            text_field(
                "sf-tag-input",
                &draft.tag_filter,
                "work",
                &app.sf_tag_focus,
                tag_focused,
                window,
                cx,
                |this, ev, _, cx| {
                    if apply_key_to_buffer(&mut this.smart_filter_draft.tag_filter, &ev, cx) {
                        cx.notify();
                    }
                },
            ),
            cx,
        ))
        .child(label_field(s.field_priority, prio_row, cx))
        .child(label_field(s.field_due_date, due_row, cx))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(theme.metrics.gap_sm)
                .child(button(
                    "sf-cancel",
                    s.btn_cancel,
                    ButtonVariant::Ghost,
                    cx,
                    cx.listener(|this, _, window, cx| {
                        this.close_overlay(window, cx);
                    }),
                ))
                .child(button(
                    "sf-save",
                    s.btn_save,
                    ButtonVariant::Primary,
                    cx,
                    cx.listener(|this, _, window, cx| {
                        this.save_smart_filter_draft(window, cx);
                    }),
                )),
        );

    modal_overlay(
        "sf-editor",
        px(460.),
        cx,
        cx.listener(|this, _, window, cx| {
            this.close_overlay(window, cx);
        }),
        body,
    )
}

fn label_field(label: &'static str, child: impl IntoElement, cx: &gpui::App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(theme.metrics.text_xs)
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(child)
}
