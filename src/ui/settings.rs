use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, Window};

use crate::app::TazkApp;
use crate::data::prefs::{FocusAlertMode, Language, MAX_WINDOW_OPACITY, MIN_WINDOW_OPACITY};
use crate::i18n::strings;
use crate::theme::{ActiveTheme as _, Rounding, WindowBlur};
use crate::ui::components::button::{button, icon_pill, ButtonVariant};
use crate::ui::components::modal::modal_overlay;
use crate::ui::components::text_field::{apply_key_to_buffer, text_field};
use crate::ui::components::toggle::toggle_row;

pub fn render_settings_overlay(
    app: &TazkApp,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> gpui::AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let blur_supported = WindowBlur::supported(cx);
    let name_focused = app.user_name_focus.is_focused(window);

    let rounding_row = div()
        .flex()
        .flex_wrap()
        .gap(theme.metrics.gap_xs)
        .child(icon_pill(
            "round-square",
            s.round_square,
            theme.rounding == Rounding::Square,
            cx,
            cx.listener(|this, _, window, cx| {
                this.prefs.rounding = Rounding::Square.id().to_string();
                this.apply_theme(window, cx);
            }),
        ))
        .child(icon_pill(
            "round-subtle",
            s.round_subtle,
            theme.rounding == Rounding::Subtle,
            cx,
            cx.listener(|this, _, window, cx| {
                this.prefs.rounding = Rounding::Subtle.id().to_string();
                this.apply_theme(window, cx);
            }),
        ))
        .child(icon_pill(
            "round-rounded",
            s.round_rounded,
            theme.rounding == Rounding::Rounded,
            cx,
            cx.listener(|this, _, window, cx| {
                this.prefs.rounding = Rounding::Rounded.id().to_string();
                this.apply_theme(window, cx);
            }),
        ))
        .child(icon_pill(
            "round-round",
            s.round_round,
            theme.rounding == Rounding::Round,
            cx,
            cx.listener(|this, _, window, cx| {
                this.prefs.rounding = Rounding::Round.id().to_string();
                this.apply_theme(window, cx);
            }),
        ));

    let opacity_pct = (app.prefs.clamped_opacity() * 100.0).round() as i32;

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
                        .child(s.settings_title),
                )
                .child(button(
                    "settings-close",
                    s.btn_close,
                    ButtonVariant::Ghost,
                    cx,
                    cx.listener(|this, _, window, cx| {
                        this.close_overlay(window, cx);
                    }),
                )),
        )
        // Profile & Language
        .child(text_field(
            "settings-name",
            &app.prefs.user_name,
            s.settings_name,
            &app.user_name_focus,
            name_focused,
            window,
            cx,
            |this, ev, _, cx| {
                if apply_key_to_buffer(&mut this.prefs.user_name, &ev, cx) {
                    let _ = this.prefs.save();
                    cx.notify();
                }
            },
        ))
        .child(section_title(s.settings_language, cx))
        .child(
            div()
                .flex()
                .gap(theme.metrics.gap_xs)
                .child(icon_pill(
                    "lang-pt",
                    "Português (BR)",
                    app.prefs.language == Language::PtBr,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.set_language(Language::PtBr, cx);
                    }),
                ))
                .child(icon_pill(
                    "lang-en",
                    "English",
                    app.prefs.language == Language::En,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.set_language(Language::En, cx);
                    }),
                ))
                .child(icon_pill(
                    "lang-es",
                    "Español",
                    app.prefs.language == Language::Es,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.set_language(Language::Es, cx);
                    }),
                )),
        )
        // Appearance & Glass controls
        .child(section_title(s.settings_appearance_section, cx))
        .child(toggle_row(
            "toggle-blur-surface",
            s.settings_blur_surface,
            app.prefs.blur_enabled,
            false,
            cx,
            cx.listener(|this, _, window, cx| {
                this.prefs.blur_enabled = !this.prefs.blur_enabled;
                this.apply_theme(window, cx);
            }),
        ))
        .child(toggle_row(
            "toggle-blur-window",
            if blur_supported {
                s.settings_blur_window.to_string()
            } else {
                format!(
                    "{} ({})",
                    s.settings_blur_window, s.settings_blur_unsupported
                )
            },
            app.prefs.window_blur && blur_supported,
            !blur_supported,
            cx,
            cx.listener(|this, _, window, cx| {
                this.prefs.window_blur = !this.prefs.window_blur;
                this.apply_theme(window, cx);
            }),
        ))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(10.))
                .child(
                    div()
                        .text_size(theme.metrics.text_sm)
                        .child(format!("{} · {opacity_pct}%", s.settings_opacity)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme.metrics.gap_xs)
                        .child(button(
                            "opacity-dec",
                            "−",
                            ButtonVariant::Secondary,
                            cx,
                            cx.listener(|this, _, window, cx| {
                                this.prefs.window_opacity =
                                    (this.prefs.window_opacity - 0.05).max(MIN_WINDOW_OPACITY);
                                this.apply_theme(window, cx);
                            }),
                        ))
                        .child(button(
                            "opacity-inc",
                            "+",
                            ButtonVariant::Secondary,
                            cx,
                            cx.listener(|this, _, window, cx| {
                                this.prefs.window_opacity =
                                    (this.prefs.window_opacity + 0.05).min(MAX_WINDOW_OPACITY);
                                this.apply_theme(window, cx);
                            }),
                        )),
                ),
        )
        .child(section_title(s.settings_rounding, cx))
        .child(rounding_row)
        // System tray
        .child(section_title(s.settings_tray_section, cx))
        .child(toggle_row(
            "toggle-close-to-tray",
            s.settings_close_to_tray,
            app.prefs.close_to_tray,
            false,
            cx,
            cx.listener(|this, _, _, cx| {
                this.prefs.close_to_tray = !this.prefs.close_to_tray;
                crate::tray::set_close_to_tray(this.prefs.close_to_tray);
                let _ = this.prefs.save();
                cx.notify();
            }),
        ))
        .child(toggle_row(
            "toggle-autostart",
            s.settings_autostart,
            crate::autostart::is_enabled(),
            false,
            cx,
            cx.listener(|this, _, _, cx| {
                let next = !crate::autostart::is_enabled();
                if let Err(err) = crate::autostart::set_enabled(next) {
                    let msg = strings(this.prefs.language).status_autostart_error;
                    this.status_message = Some(format!("{msg}: {err}"));
                }
                cx.notify();
            }),
        ))
        // Focus Preferences
        .child(section_title(s.settings_focus_section, cx))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(theme.metrics.gap_xs)
                .child(icon_pill(
                    "alert-sound",
                    s.alert_sound,
                    app.prefs.focus_alert_mode == FocusAlertMode::SoundAndNotify,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.set_alert_mode(FocusAlertMode::SoundAndNotify, cx);
                    }),
                ))
                .child(icon_pill(
                    "alert-notify",
                    s.alert_notify,
                    app.prefs.focus_alert_mode == FocusAlertMode::NotifyOnly,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.set_alert_mode(FocusAlertMode::NotifyOnly, cx);
                    }),
                ))
                .child(icon_pill(
                    "alert-silent",
                    s.alert_silent,
                    app.prefs.focus_alert_mode == FocusAlertMode::Silent,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.set_alert_mode(FocusAlertMode::Silent, cx);
                    }),
                )),
        )
        .child(toggle_row(
            "toggle-auto-break",
            s.settings_auto_break,
            app.prefs.auto_start_break,
            false,
            cx,
            cx.listener(|this, _, _, cx| {
                this.prefs.auto_start_break = !this.prefs.auto_start_break;
                let _ = this.prefs.save();
                cx.notify();
            }),
        ))
        .child(toggle_row(
            "toggle-auto-next",
            s.settings_auto_next,
            app.prefs.auto_start_next_pomodoro,
            false,
            cx,
            cx.listener(|this, _, _, cx| {
                this.prefs.auto_start_next_pomodoro = !this.prefs.auto_start_next_pomodoro;
                let _ = this.prefs.save();
                cx.notify();
            }),
        ))
        // Backup & Restore
        .child(section_title(s.settings_backup_section, cx))
        .child(
            div()
                .flex()
                .gap(theme.metrics.gap_sm)
                .child(button(
                    "btn-export-json",
                    s.settings_export,
                    ButtonVariant::Glass,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.export_backup(cx);
                    }),
                ))
                .child(button(
                    "btn-import-json",
                    s.settings_import,
                    ButtonVariant::Glass,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.import_backup(cx);
                    }),
                )),
        )
        // Local Syncthing folder sync (tazk-linux.json <-> tazk-*.json)
        .child(section_title(s.syncthing_section, cx))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(theme.metrics.gap_sm)
                .child(
                    div()
                        .flex_1()
                        .text_size(theme.metrics.text_xs)
                        .text_color(theme.muted_foreground)
                        .overflow_hidden()
                        .child(if app.prefs.syncthing_dir.is_empty() {
                            s.syncthing_no_folder.to_string()
                        } else {
                            app.prefs.syncthing_dir.clone()
                        }),
                )
                .child(button(
                    "btn-syncthing-dir",
                    s.syncthing_folder_btn,
                    ButtonVariant::Secondary,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.pick_syncthing_folder(cx);
                    }),
                ))
                .child(button(
                    "btn-syncthing-sync",
                    s.syncthing_sync_btn,
                    ButtonVariant::Primary,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        this.run_syncthing_sync(cx);
                    }),
                )),
        )
        .when_some(app.status_message.clone(), |this, msg| {
            this.child(
                div()
                    .text_size(theme.metrics.text_xs)
                    .text_color(theme.status_success)
                    .child(msg),
            )
        });

    modal_overlay(
        "settings-overlay",
        px(540.),
        cx,
        cx.listener(|this, _, window, cx| {
            this.close_overlay(window, cx);
        }),
        body,
    )
}

fn section_title(label: &'static str, cx: &gpui::App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .pt(px(4.))
        .text_size(theme.metrics.text_xs)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.muted_foreground)
        .child(label)
}
