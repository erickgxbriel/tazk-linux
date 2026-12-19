use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, Window};

use crate::app::{Overlay, Tab, TazkApp};
use crate::i18n::strings;
use crate::icons::icon;
use crate::theme::ActiveTheme as _;
use crate::ui::motion::{Pressing as _, PRESS_SCALE};

pub fn render_sidebar(
    app: &TazkApp,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> impl IntoElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);

    let nav_items = [
        (Tab::Tasks, s.tab_tasks, "icons/circle-check.svg"),
        (Tab::Calendar, s.tab_calendar, "icons/calendar.svg"),
        (Tab::Focus, s.tab_focus, "icons/clock.svg"),
        (Tab::Habits, s.tab_habits, "icons/sparkles.svg"),
        (Tab::Notes, s.tab_notes, "icons/file-text.svg"),
    ];

    let mut nav = div().flex().flex_col().gap(px(2.));
    for (tab, label, icon_path) in nav_items {
        let active = app.active_tab == tab && app.overlay.is_none();
        let bg = if active {
            theme.sidebar_accent
        } else {
            gpui::transparent_black()
        };
        let fg = if active {
            theme.foreground
        } else {
            theme.muted_foreground
        };
        let hover_bg = if active {
            theme.sidebar_accent
        } else {
            theme.secondary_hover
        };

        let item = div()
            .id(("nav-tab", tab as usize))
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(36.))
            .px(px(12.))
            .rounded(px(9.))
            .bg(bg)
            .text_color(fg)
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg).text_color(theme.foreground))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_tab(tab, cx);
            }))
            .pressing(("nav-tab", tab as usize), PRESS_SCALE, window, cx)
            .child(icon(icon_path, px(17.), fg))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(label),
            );

        nav = nav.child(item);
    }

    let make_footer_item = |id: &'static str,
                            label: &'static str,
                            icon_path: &'static str,
                            overlay: Overlay,
                            window: &mut Window,
                            cx: &mut Context<TazkApp>| {
        let active = app.overlay.as_ref() == Some(&overlay);
        let bg = if active {
            theme.sidebar_accent
        } else {
            gpui::transparent_black()
        };
        let fg = if active {
            theme.foreground
        } else {
            theme.muted_foreground
        };
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(34.))
            .px(px(12.))
            .rounded(px(9.))
            .bg(bg)
            .text_color(fg)
            .cursor_pointer()
            .hover(move |s| s.bg(theme.secondary_hover).text_color(theme.foreground))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_overlay(overlay.clone(), window, cx);
            }))
            .pressing(id, PRESS_SCALE, window, cx)
            .child(icon(icon_path, px(16.), fg))
            .child(
                div()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::NORMAL)
                    .child(label),
            )
    };

    let stats_btn = make_footer_item(
        "nav-stats",
        s.stats_title,
        "icons/gauge.svg",
        Overlay::Stats,
        window,
        cx,
    );
    let settings_btn = make_footer_item(
        "nav-settings",
        s.settings_title,
        "icons/settings.svg",
        Overlay::Settings,
        window,
        cx,
    );

    let search_btn = div()
        .id("sidebar-search-btn")
        .flex()
        .items_center()
        .justify_between()
        .h(px(36.))
        .px(px(12.))
        .rounded(px(9.))
        .text_size(px(14.))
        .text_color(theme.muted_foreground)
        .flex_shrink_0()
        .overflow_hidden()
        .cursor_pointer()
        .hover(move |s| s.bg(theme.secondary_hover).text_color(theme.foreground))
        .on_click(cx.listener(|this, _, window, cx| {
            cx.stop_propagation();
            if this.overlay.is_some() || this.context_menu.is_some() {
                return;
            }
            this.open_overlay(Overlay::Search, window, cx);
        }))
        .pressing("sidebar-search-btn", PRESS_SCALE, window, cx)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(icon("icons/search.svg", px(17.), theme.muted_foreground))
                .child(s.search_title),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(theme.muted_foreground.opacity(0.45))
                .child("Ctrl+K"),
        );

    div()
        .w(px(214.))
        .h_full()
        .flex()
        .flex_col()
        .justify_between()
        .px(px(10.))
        .pt(px(10.))
        .pb(px(12.))
        .bg(theme.sidebar)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(search_btn)
                .child(
                    div()
                        .px(px(12.))
                        .pt(px(6.))
                        .pb(px(2.))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground.opacity(0.65))
                        .child("Workspace"),
                )
                .child(nav),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .pt(px(10.))
                .child(stats_btn)
                .child(settings_btn),
        )
}
