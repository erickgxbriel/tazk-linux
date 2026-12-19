use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, Window};

use crate::app::TazkApp;
use crate::domain::search::search_all;
use crate::i18n::strings;
use crate::theme::ActiveTheme as _;
use crate::ui::components::badge::badge;
use crate::ui::components::modal::modal_overlay;
use crate::ui::components::text_field::{apply_key_to_buffer, text_field};

pub fn render_search_overlay(
    app: &TazkApp,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> gpui::AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let focused = app.search_focus.is_focused(window);

    let results = search_all(
        &app.search_query,
        &app.tasks,
        &app.subtasks,
        &app.notes,
        &app.habits,
        &app.focus_sessions,
    );

    let mut rows = div().flex().flex_col().gap(theme.metrics.gap_xs);
    for t in results.tasks {
        let tid = t.id;
        rows = rows.child(
            div()
                .id(("sr-task", tid as usize))
                .flex()
                .items_center()
                .justify_between()
                .p(px(10.))
                .rounded(theme.radius)
                .bg(theme.secondary)
                .cursor_pointer()
                .hover(move |s| s.bg(theme.secondary_hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_edit_task(tid, window, cx);
                }))
                .child(div().text_size(theme.metrics.text_sm).child(t.title))
                .child(badge(s.tab_tasks, theme.status_info, cx)),
        );
    }
    for n in results.notes {
        let nid = n.id;
        rows = rows.child(
            div()
                .id(("sr-note", nid as usize))
                .flex()
                .items_center()
                .justify_between()
                .p(px(10.))
                .rounded(theme.radius)
                .bg(theme.secondary)
                .cursor_pointer()
                .hover(move |s| s.bg(theme.secondary_hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_edit_note(nid, window, cx);
                }))
                .child(div().text_size(theme.metrics.text_sm).child(n.title))
                .child(badge(s.tab_notes, theme.status_warning, cx)),
        );
    }
    for h in results.habits {
        let hid = h.id;
        rows = rows.child(
            div()
                .id(("sr-habit", hid as usize))
                .flex()
                .items_center()
                .justify_between()
                .p(px(10.))
                .rounded(theme.radius)
                .bg(theme.secondary)
                .cursor_pointer()
                .hover(move |s| s.bg(theme.secondary_hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_edit_habit(hid, window, cx);
                }))
                .child(div().text_size(theme.metrics.text_sm).child(h.name))
                .child(badge(s.tab_habits, theme.status_success, cx)),
        );
    }
    for (sess, task_title) in results.focus_sessions {
        let label = task_title.unwrap_or_else(|| s.tab_focus.to_string());
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .p(px(10.))
                .rounded(theme.radius)
                .bg(theme.secondary)
                .child(div().text_size(theme.metrics.text_sm).child(label))
                .child(badge(
                    format!("{} min", sess.net_focus_seconds / 60),
                    theme.status_warning,
                    cx,
                )),
        );
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_md)
        .child(
            div()
                .text_size(theme.metrics.text_lg)
                .font_weight(FontWeight::BOLD)
                .child(s.search_hint),
        )
        .child(text_field(
            "global-search-input",
            &app.search_query,
            s.search_hint,
            &app.search_focus,
            focused,
            window,
            cx,
            |this, ev, window, cx| {
                if ev.keystroke.key == "escape" {
                    this.close_overlay(window, cx);
                } else if apply_key_to_buffer(&mut this.search_query, &ev, cx) {
                    cx.notify();
                }
            },
        ))
        .child(rows);

    modal_overlay(
        "search-overlay",
        px(540.),
        cx,
        cx.listener(|this, _, window, cx| {
            this.close_overlay(window, cx);
        }),
        body,
    )
}
