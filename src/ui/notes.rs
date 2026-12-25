use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, Window};

use crate::app::TazkApp;
use crate::domain::markdown::{parse_markdown_blocks, MdBlock};
use crate::i18n::strings;
use crate::icons::icon;
use crate::theme::ActiveTheme as _;
use crate::ui::components::badge::badge;
use crate::ui::components::button::{button, icon_pill, ButtonVariant};
use crate::ui::components::card::glass_card;
use crate::ui::components::text_field::apply_key_to_buffer;
use crate::ui::glass::Glass as _;
use crate::ui::motion::{Pressing as _, PRESS_SCALE, PRESS_SCALE_CARD};

pub fn render_notes(
    app: &TazkApp,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> impl IntoElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);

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
                        .text_size(px(24.))
                        .font_weight(FontWeight::BOLD)
                        .child(s.tab_notes),
                )
                .child(icon_pill(
                    "notes-trash-toggle",
                    s.notes_trash,
                    app.notes_show_trash,
                    cx,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.notes_show_trash = !this.notes_show_trash;
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .id("notes-layout-toggle")
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(30.))
                        .h(px(30.))
                        .rounded(theme.radius_sm)
                        .bg(theme.secondary)
                        .border_1()
                        .border_color(theme.border)
                        .cursor_pointer()
                        .hover(move |st| st.bg(theme.secondary_hover))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.notes_grid_layout = !this.notes_grid_layout;
                            this.prefs.notes_grid_layout = this.notes_grid_layout;
                            let _ = this.prefs.save();
                            cx.notify();
                        }))
                        .child(icon(
                            if app.notes_grid_layout {
                                "icons/list.svg"
                            } else {
                                "icons/layout-grid.svg"
                            },
                            px(15.),
                            theme.foreground,
                        )),
                ),
        )
        .child(button(
            "btn-new-note",
            format!("+ {}", s.notes_new),
            ButtonVariant::Primary,
            cx,
            cx.listener(|this, _, window, cx| {
                this.open_new_note(window, cx);
            }),
        ));

    let items: Vec<_> = app
        .notes
        .iter()
        .filter(|n| {
            if app.notes_show_trash {
                n.deleted_at_millis.is_some()
            } else {
                n.deleted_at_millis.is_none()
            }
        })
        .cloned()
        .collect();

    if items.is_empty() {
        return div()
            .flex()
            .flex_col()
            .gap(theme.metrics.gap_lg)
            .child(header)
            .child(
                glass_card(cx)
                    .items_center()
                    .py(px(48.))
                    .gap(px(8.))
                    .child(icon(
                        "icons/file-text.svg",
                        px(28.),
                        theme.muted_foreground.opacity(0.6),
                    ))
                    .child(
                        div()
                            .text_size(theme.metrics.text_lg)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if app.notes_show_trash {
                                s.notes_trash_empty
                            } else {
                                s.notes_empty
                            }),
                    ),
            );
    }

    let mut container = div().w_full().flex().gap(px(12.));
    container = if app.notes_grid_layout {
        container.flex_wrap().items_start()
    } else {
        container.flex_col()
    };

    for note in items {
        let nid = note.id;
        let is_trash = note.deleted_at_millis.is_some();
        let blocks = parse_markdown_blocks(&note.content);

        let mut preview = div().flex().flex_col().gap(px(4.));
        for (bi, block) in blocks.into_iter().take(6).enumerate() {
            match block {
                MdBlock::Heading { text, .. } => {
                    preview = preview.child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(text),
                    );
                }
                MdBlock::Checklist {
                    line_index,
                    checked,
                    text,
                } => {
                    preview = preview.child(
                        div()
                            .id(("note-chk", (nid as usize) * 1000 + bi))
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if !is_trash {
                                    this.toggle_note_checklist(nid, line_index, cx);
                                }
                            }))
                            .child(icon(
                                if checked {
                                    "icons/circle-check.svg"
                                } else {
                                    "icons/plus.svg"
                                },
                                px(13.),
                                if checked {
                                    theme.status_success
                                } else {
                                    theme.muted_foreground
                                },
                            ))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(if checked {
                                        theme.muted_foreground
                                    } else {
                                        theme.foreground.opacity(0.9)
                                    })
                                    .when(checked, |this| this.line_through())
                                    .child(text),
                            ),
                    );
                }
                MdBlock::Bullet { text } => {
                    preview = preview.child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.muted_foreground)
                            .child(format!("• {text}")),
                    );
                }
                MdBlock::CodeLine { text } => {
                    preview = preview.child(
                        div()
                            .px(px(7.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(gpui::rgba(0xffffff0d))
                            .text_size(px(11.5))
                            .text_color(theme.status_info)
                            .child(text),
                    );
                }
                MdBlock::Paragraph { text } => {
                    preview = preview.child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.muted_foreground)
                            .child(text),
                    );
                }
            }
        }

        let card_actions = if is_trash {
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(button(
                    ("note-restore", nid as usize),
                    s.notes_restore,
                    ButtonVariant::Glass,
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.restore_note(nid, cx);
                    }),
                ))
                .child(button(
                    ("note-purge", nid as usize),
                    s.btn_delete,
                    ButtonVariant::Danger,
                    cx,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.delete_note_forever(nid, cx);
                    }),
                ))
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(2.))
                .child(
                    div()
                        .id(("note-pin", nid as usize))
                        .p(px(5.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(move |st| st.bg(theme.secondary_hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_note_pin(nid, cx);
                        }))
                        .child(icon(
                            "icons/pin.svg",
                            px(13.),
                            if note.is_pinned {
                                theme.status_warning
                            } else {
                                theme.muted_foreground.opacity(0.7)
                            },
                        )),
                )
                .child(
                    div()
                        .id(("note-more", nid as usize))
                        .px(px(5.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .text_size(px(14.))
                        .text_color(theme.muted_foreground.opacity(0.55))
                        .cursor_pointer()
                        .hover(move |st| st.bg(theme.secondary_hover).text_color(theme.foreground))
                        .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.open_context_menu(
                                crate::app::ContextTarget::Note {
                                    id: nid,
                                    in_trash: false,
                                },
                                ev.position(),
                                cx,
                            );
                        }))
                        .child("⋯"),
                )
        };

        let mut card = div()
            .id(("note-card", nid as usize))
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(16.))
            .rounded(px(14.))
            .bg(gpui::rgb(0x141416))
            .border_1()
            .border_color(if note.is_pinned {
                theme.status_warning.opacity(0.45)
            } else {
                gpui::rgba(0xffffff14).into()
            })
            .cursor_pointer()
            .hover(move |st| st.bg(gpui::rgb(0x1c1c1f)))
            .on_click(cx.listener(move |this, _, window, cx| {
                if !is_trash {
                    this.open_edit_note(nid, window, cx);
                }
            }))
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.open_context_menu(
                        crate::app::ContextTarget::Note {
                            id: nid,
                            in_trash: is_trash,
                        },
                        ev.position,
                        cx,
                    );
                }),
            )
            .pressing(("note-card", nid as usize), PRESS_SCALE_CARD, window, cx);

        if app.notes_grid_layout {
            card = card.w(px(268.)).flex_shrink_0();
        } else {
            card = card.w_full();
        }

        card = card
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(if note.title.trim().is_empty() {
                                s.notes_untitled.to_string()
                            } else {
                                note.title.clone()
                            }),
                    )
                    .child(card_actions),
            )
            .child(preview)
            .when(!note.tags.trim().is_empty(), |this| {
                let mut tags_row = div().flex().flex_wrap().gap(px(4.)).pt(px(4.));
                for tag in note
                    .tags
                    .split(',')
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                {
                    tags_row = tags_row.child(badge(format!("#{tag}"), theme.muted_foreground, cx));
                }
                this.child(tags_row)
            });

        container = container.child(card);
    }

    div()
        .flex()
        .flex_col()
        .gap(theme.metrics.gap_lg)
        .child(header)
        .child(container)
}

/// Single-column, distraction-free Note Editor modeled on Tazk Android's `NoteEditorSheet`:
/// borderless title + body canvas with inline cursor (zero split pane) and floating glass dock.
pub fn render_note_editor(
    app: &TazkApp,
    window: &mut Window,
    cx: &mut Context<TazkApp>,
) -> gpui::AnyElement {
    let theme = *cx.theme();
    let s = strings(app.prefs.language);
    let draft = &app.note_draft;
    let edit_id = draft.editing_id;
    let title_focused = app.note_title_focus.is_focused(window);
    let content_focused = app.note_content_focus.is_focused(window);
    let tags_focused = app.note_tags_focus.is_focused(window);

    let title_focus = app.note_title_focus.clone();
    let content_focus = app.note_content_focus.clone();
    let tags_focus = app.note_tags_focus.clone();

    let active_line_text = draft
        .content
        .split('\n')
        .nth(app.note_active_line)
        .unwrap_or("")
        .trim_end();
    let is_h1 = active_line_text.starts_with("# ");
    let is_h2 = active_line_text.starts_with("## ");
    let is_h3 = active_line_text.starts_with("### ");
    let is_chk = active_line_text.starts_with("- [ ] ")
        || active_line_text.starts_with("- [x] ")
        || active_line_text.starts_with("- [X] ");
    let is_bul =
        !is_chk && (active_line_text.starts_with("- ") || active_line_text.starts_with("* "));
    let is_num = parse_numbered_line(active_line_text).is_some();
    let is_quo = active_line_text.starts_with("> ");
    let is_plain = !is_h1 && !is_h2 && !is_h3 && !is_chk && !is_bul && !is_num && !is_quo;
    let is_bold_fmt = active_line_text.starts_with("**")
        && active_line_text.ends_with("**")
        && active_line_text.len() > 4;
    let is_italic_fmt = !is_bold_fmt
        && active_line_text.starts_with('*')
        && active_line_text.ends_with('*')
        && active_line_text.len() > 2;
    let is_underline_fmt = active_line_text.starts_with("<u>")
        && active_line_text.ends_with("</u>")
        && active_line_text.len() > 7;
    let is_strike_fmt = active_line_text.starts_with("~~")
        && active_line_text.ends_with("~~")
        && active_line_text.len() > 4;
    let is_hl_fmt = active_line_text.starts_with("==")
        && active_line_text.ends_with("==")
        && active_line_text.len() > 4;
    let is_code_fmt = active_line_text.starts_with('`')
        && active_line_text.ends_with('`')
        && active_line_text.len() > 2;
    let is_code_block_active = active_line_text.starts_with("```");

    let active_bg = gpui::rgba(0xffffff20);
    let active_border = gpui::rgba(0xffffff2a);
    let hover_bg = gpui::rgba(0xffffff14);

    let dock_text_btn = |id: &'static str,
                         label: &'static str,
                         prefix: &'static str,
                         active: bool,
                         size: f32,
                         weight: FontWeight,
                         window: &mut Window,
                         cx: &mut Context<TazkApp>| {
        div()
            .id(id)
            .min_w(px(32.))
            .px(px(8.))
            .h(px(32.))
            .rounded(px(999.))
            .border_1()
            .border_color(if active {
                active_border.into()
            } else {
                gpui::transparent_black()
            })
            .bg(if active {
                active_bg.into()
            } else {
                gpui::transparent_black()
            })
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(size))
            .font_weight(weight)
            .text_color(if active {
                theme.foreground
            } else {
                theme.foreground.opacity(0.72)
            })
            .cursor_pointer()
            .hover(move |st| st.bg(hover_bg).text_color(theme.foreground))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.note_toggle_active_line_prefix(prefix, window, cx);
            }))
            .pressing(id, PRESS_SCALE, window, cx)
            .child(label)
    };

    let dock_icon_btn = |id: &'static str,
                         svg_path: &'static str,
                         prefix: &'static str,
                         active: bool,
                         window: &mut Window,
                         cx: &mut Context<TazkApp>| {
        let fg = if active {
            theme.foreground
        } else {
            theme.foreground.opacity(0.74)
        };
        div()
            .id(id)
            .w(px(32.))
            .h(px(32.))
            .rounded(px(999.))
            .border_1()
            .border_color(if active {
                active_border.into()
            } else {
                gpui::transparent_black()
            })
            .bg(if active {
                active_bg.into()
            } else {
                gpui::transparent_black()
            })
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |st| st.bg(hover_bg))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.note_toggle_active_line_prefix(prefix, window, cx);
            }))
            .pressing(id, PRESS_SCALE, window, cx)
            .child(icon(svg_path, px(15.), fg))
    };

    let can_undo = !app.note_undo_stack.is_empty();
    let can_redo = !app.note_redo_stack.is_empty();
    let word_count = draft.content.split_whitespace().count();

    let dock_sep = || {
        div()
            .w(px(1.))
            .h(px(16.))
            .mx(px(4.))
            .bg(gpui::rgba(0xffffff1a))
    };

    let format_icon_btn = |id: &'static str,
                           svg_path: &'static str,
                           open: &'static str,
                           close: &'static str,
                           active: bool,
                           tint: gpui::Hsla,
                           window: &mut Window,
                           cx: &mut Context<TazkApp>| {
        let fg = if active {
            tint
        } else {
            theme.foreground.opacity(0.74)
        };
        div()
            .id(id)
            .w(px(32.))
            .h(px(32.))
            .rounded(px(999.))
            .border_1()
            .border_color(if active {
                tint.opacity(0.45)
            } else {
                gpui::transparent_black()
            })
            .bg(if active {
                tint.opacity(0.18)
            } else {
                gpui::transparent_black()
            })
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |st| st.bg(hover_bg))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.note_toggle_active_line_wrap(open, close, window, cx);
            }))
            .pressing(id, PRESS_SCALE, window, cx)
            .child(icon(svg_path, px(15.), fg))
    };

    let dock = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_center()
        .gap(px(3.))
        .px(px(10.))
        .py(px(6.))
        .rounded(px(999.))
        .border_1()
        .border_color(gpui::rgba(0xffffff22))
        .bg(gpui::rgba(0x161619ee))
        .shadow_lg()
        .frost()
        // Paragraph styles (Aa, H1, H2, H3)
        .child(dock_text_btn(
            "dock-plain",
            "Aa",
            "",
            is_plain,
            12.5,
            FontWeight::MEDIUM,
            window,
            cx,
        ))
        .child(dock_text_btn(
            "dock-h1",
            "H1",
            "# ",
            is_h1,
            13.,
            FontWeight::BOLD,
            window,
            cx,
        ))
        .child(dock_text_btn(
            "dock-h2",
            "H2",
            "## ",
            is_h2,
            12.,
            FontWeight::SEMIBOLD,
            window,
            cx,
        ))
        .child(dock_text_btn(
            "dock-h3",
            "H3",
            "### ",
            is_h3,
            11.,
            FontWeight::MEDIUM,
            window,
            cx,
        ))
        .child(dock_sep())
        // Lists (Checklist, Bullet, Numbered)
        .child(dock_icon_btn(
            "dock-chk",
            "icons/square-check.svg",
            "- [ ] ",
            is_chk,
            window,
            cx,
        ))
        .child(dock_icon_btn(
            "dock-bul",
            "icons/list.svg",
            "- ",
            is_bul,
            window,
            cx,
        ))
        .child(dock_icon_btn(
            "dock-num",
            "icons/list-ordered.svg",
            "1. ",
            is_num,
            window,
            cx,
        ))
        .child(dock_sep())
        // Blocks (Quote, Divider, Code Block)
        .child(dock_icon_btn(
            "dock-quo",
            "icons/quote.svg",
            "> ",
            is_quo,
            window,
            cx,
        ))
        .child(
            div()
                .id("dock-div")
                .w(px(32.))
                .h(px(32.))
                .rounded(px(999.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |st| st.bg(hover_bg))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.push_note_undo();
                    if !this.note_draft.content.is_empty()
                        && !this.note_draft.content.ends_with('\n')
                    {
                        this.note_draft.content.push('\n');
                    }
                    this.note_draft.content.push_str("---\n");
                    this.note_active_line = this
                        .note_draft
                        .content
                        .split('\n')
                        .count()
                        .saturating_sub(1);
                    this.note_scroll_handle.scroll_to_bottom();
                    this.note_content_focus.focus(window, cx);
                    cx.notify();
                }))
                .pressing("dock-div", PRESS_SCALE, window, cx)
                .child(icon(
                    "icons/minus.svg",
                    px(15.),
                    theme.foreground.opacity(0.74),
                )),
        )
        .child(
            div()
                .id("dock-code-block")
                .w(px(32.))
                .h(px(32.))
                .rounded(px(999.))
                .border_1()
                .border_color(if is_code_block_active {
                    theme.status_info.opacity(0.45)
                } else {
                    gpui::transparent_black()
                })
                .bg(if is_code_block_active {
                    theme.status_info.opacity(0.18)
                } else {
                    gpui::transparent_black()
                })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |st| st.bg(hover_bg))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.note_toggle_code_block(window, cx);
                }))
                .pressing("dock-code-block", PRESS_SCALE, window, cx)
                .child(icon(
                    "icons/code-xml.svg",
                    px(15.),
                    if is_code_block_active {
                        theme.status_info
                    } else {
                        theme.foreground.opacity(0.74)
                    },
                )),
        )
        .child(dock_sep())
        // Text formats (Bold, Italic, Underline, Strike, Highlight, Inline Code)
        .child(
            div()
                .id("fmt-b")
                .w(px(30.))
                .h(px(32.))
                .rounded(px(999.))
                .border_1()
                .border_color(if is_bold_fmt {
                    active_border.into()
                } else {
                    gpui::transparent_black()
                })
                .bg(if is_bold_fmt {
                    active_bg.into()
                } else {
                    gpui::transparent_black()
                })
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.5))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(if is_bold_fmt {
                    theme.foreground
                } else {
                    theme.foreground.opacity(0.78)
                })
                .cursor_pointer()
                .hover(move |st| st.bg(hover_bg).text_color(theme.foreground))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.note_toggle_active_line_wrap("**", "**", window, cx);
                }))
                .pressing("fmt-b", PRESS_SCALE, window, cx)
                .child("B"),
        )
        .child(
            div()
                .id("fmt-i")
                .w(px(30.))
                .h(px(32.))
                .rounded(px(999.))
                .border_1()
                .border_color(if is_italic_fmt {
                    active_border.into()
                } else {
                    gpui::transparent_black()
                })
                .bg(if is_italic_fmt {
                    active_bg.into()
                } else {
                    gpui::transparent_black()
                })
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .italic()
                .text_color(if is_italic_fmt {
                    theme.foreground
                } else {
                    theme.foreground.opacity(0.78)
                })
                .cursor_pointer()
                .hover(move |st| st.bg(hover_bg).text_color(theme.foreground))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.note_toggle_active_line_wrap("*", "*", window, cx);
                }))
                .pressing("fmt-i", PRESS_SCALE, window, cx)
                .child("I"),
        )
        .child(
            div()
                .id("fmt-u")
                .w(px(30.))
                .h(px(32.))
                .rounded(px(999.))
                .border_1()
                .border_color(if is_underline_fmt {
                    active_border.into()
                } else {
                    gpui::transparent_black()
                })
                .bg(if is_underline_fmt {
                    active_bg.into()
                } else {
                    gpui::transparent_black()
                })
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .underline()
                .text_color(if is_underline_fmt {
                    theme.foreground
                } else {
                    theme.foreground.opacity(0.78)
                })
                .cursor_pointer()
                .hover(move |st| st.bg(hover_bg).text_color(theme.foreground))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.note_toggle_active_line_wrap("<u>", "</u>", window, cx);
                }))
                .pressing("fmt-u", PRESS_SCALE, window, cx)
                .child("U"),
        )
        .child(
            div()
                .id("fmt-s")
                .w(px(30.))
                .h(px(32.))
                .rounded(px(999.))
                .border_1()
                .border_color(if is_strike_fmt {
                    active_border.into()
                } else {
                    gpui::transparent_black()
                })
                .bg(if is_strike_fmt {
                    active_bg.into()
                } else {
                    gpui::transparent_black()
                })
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .line_through()
                .text_color(if is_strike_fmt {
                    theme.foreground
                } else {
                    theme.foreground.opacity(0.78)
                })
                .cursor_pointer()
                .hover(move |st| st.bg(hover_bg).text_color(theme.foreground))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.note_toggle_active_line_wrap("~~", "~~", window, cx);
                }))
                .pressing("fmt-s", PRESS_SCALE, window, cx)
                .child("S"),
        )
        .child(format_icon_btn(
            "fmt-hl",
            "icons/highlighter.svg",
            "==",
            "==",
            is_hl_fmt,
            theme.status_warning,
            window,
            cx,
        ))
        .child(format_icon_btn(
            "fmt-cd",
            "icons/code.svg",
            "`",
            "`",
            is_code_fmt,
            theme.status_info,
            window,
            cx,
        ));

    let top_bar = div()
        .id("note-ed-topbar")
        .flex_shrink_0()
        .relative()
        .w_full()
        .bg(gpui::rgb(0x0b0b0b))
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .px(px(16.))
        .py(px(10.))
        .border_b_1()
        .border_color(gpui::rgba(0xffffff12))
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(button(
                    "note-ed-back",
                    format!("← {}", s.btn_close),
                    ButtonVariant::Ghost,
                    cx,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        if !this.note_draft.title.trim().is_empty()
                            || !this.note_draft.content.trim().is_empty()
                        {
                            this.save_note_draft(window, cx);
                        } else {
                            this.close_overlay(window, cx);
                        }
                    }),
                ))
                .child(
                    div()
                        .id("note-ed-undo")
                        .px(px(8.))
                        .py(px(5.))
                        .rounded(px(6.))
                        .text_size(px(13.))
                        .text_color(if can_undo {
                            theme.foreground
                        } else {
                            theme.muted_foreground.opacity(0.35)
                        })
                        .when(can_undo, |this| {
                            this.cursor_pointer()
                                .hover(move |st| st.bg(theme.secondary_hover))
                                .on_click(cx.listener(|this, _, _, cx| this.note_undo(cx)))
                        })
                        .child("↶"),
                )
                .child(
                    div()
                        .id("note-ed-redo")
                        .px(px(8.))
                        .py(px(5.))
                        .rounded(px(6.))
                        .text_size(px(13.))
                        .text_color(if can_redo {
                            theme.foreground
                        } else {
                            theme.muted_foreground.opacity(0.35)
                        })
                        .when(can_redo, |this| {
                            this.cursor_pointer()
                                .hover(move |st| st.bg(theme.secondary_hover))
                                .on_click(cx.listener(|this, _, _, cx| this.note_redo(cx)))
                        })
                        .child("↷"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.muted_foreground.opacity(0.6))
                        .child(format!("{word_count} w")),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .id("note-ed-pin")
                        .p(px(7.))
                        .rounded(px(8.))
                        .cursor_pointer()
                        .hover(move |st| st.bg(theme.secondary_hover))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.note_draft.is_pinned = !this.note_draft.is_pinned;
                            cx.notify();
                        }))
                        .child(icon(
                            "icons/pin.svg",
                            px(15.),
                            if draft.is_pinned {
                                theme.status_warning
                            } else {
                                theme.muted_foreground
                            },
                        )),
                )
                .when_some(edit_id, |this, id| {
                    this.child(button(
                        "note-ed-to-task",
                        s.notes_to_task,
                        ButtonVariant::Glass,
                        cx,
                        cx.listener(move |this, _, window, cx| {
                            this.convert_note_to_task(id, window, cx);
                        }),
                    ))
                    .child(button(
                        "note-ed-export",
                        s.notes_export_md,
                        ButtonVariant::Glass,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.export_note_md(id, cx);
                        }),
                    ))
                    .child(
                        div()
                            .id("note-ed-trash")
                            .p(px(7.))
                            .rounded(px(8.))
                            .cursor_pointer()
                            .hover(move |st| st.bg(theme.danger.opacity(0.45)))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.soft_delete_note(id, window, cx);
                            }))
                            .child(icon("icons/trash-2.svg", px(15.), theme.status_error)),
                    )
                })
                .child(button(
                    "note-ed-save",
                    s.btn_save,
                    ButtonVariant::Primary,
                    cx,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.save_note_draft(window, cx);
                    }),
                )),
        );

    let title_text = if draft.title.is_empty() {
        if title_focused {
            "|".to_string()
        } else {
            s.field_title.to_string()
        }
    } else if title_focused {
        format!("{}|", draft.title)
    } else {
        draft.title.clone()
    };

    let tags_text = if draft.tags.is_empty() {
        if tags_focused {
            "# |".to_string()
        } else {
            format!("# {}", s.field_tags)
        }
    } else if tags_focused {
        format!("# {}|", draft.tags)
    } else {
        format!("# {}", draft.tags)
    };

    let raw_lines: Vec<&str> = if draft.content.is_empty() {
        vec![]
    } else {
        draft.content.split('\n').collect()
    };
    let active_idx = app.note_active_line.min(raw_lines.len().saturating_sub(1));

    let mut in_code_fence = false;
    let mut formatted_body = div().flex().flex_col().flex_shrink_0().gap(px(6.));
    if raw_lines.is_empty() {
        formatted_body = formatted_body.child(
            div()
                .text_size(px(15.))
                .text_color(if content_focused {
                    theme.foreground
                } else {
                    theme.muted_foreground.opacity(0.42)
                })
                .child(if content_focused {
                    "|".to_string()
                } else {
                    s.notes_placeholder.to_string()
                }),
        );
    } else {
        for (i, line) in raw_lines.into_iter().enumerate() {
            let is_active = content_focused && i == active_idx;
            let cursor = if is_active { "|" } else { "" };
            let trimmed = line.trim_end();
            let line_focus = content_focus.clone();

            let line_el: gpui::AnyElement = if let Some(rest) = trimmed.strip_prefix("# ") {
                div()
                    .id(("ed-line", i))
                    .cursor_text()
                    .pt(px(8.))
                    .text_size(px(22.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.foreground)
                    .when(is_active, |this| {
                        this.bg(gpui::rgba(0xffffff06)).rounded(px(4.))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.note_active_line = i;
                        this.note_select_all_target = None;
                        line_focus.focus(window, cx);
                        cx.notify();
                    }))
                    .child(render_inline_spans_row(
                        rest,
                        cursor,
                        22.,
                        theme.foreground,
                        &theme,
                    ))
                    .into_any_element()
            } else if let Some(rest) = trimmed.strip_prefix("## ") {
                div()
                    .id(("ed-line", i))
                    .cursor_text()
                    .pt(px(6.))
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.foreground)
                    .when(is_active, |this| {
                        this.bg(gpui::rgba(0xffffff06)).rounded(px(4.))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.note_active_line = i;
                        this.note_select_all_target = None;
                        line_focus.focus(window, cx);
                        cx.notify();
                    }))
                    .child(render_inline_spans_row(
                        rest,
                        cursor,
                        18.,
                        theme.foreground,
                        &theme,
                    ))
                    .into_any_element()
            } else if let Some(rest) = trimmed.strip_prefix("### ") {
                div()
                    .id(("ed-line", i))
                    .cursor_text()
                    .pt(px(4.))
                    .text_size(px(15.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .when(is_active, |this| {
                        this.bg(gpui::rgba(0xffffff06)).rounded(px(4.))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.note_active_line = i;
                        this.note_select_all_target = None;
                        line_focus.focus(window, cx);
                        cx.notify();
                    }))
                    .child(render_inline_spans_row(
                        rest,
                        cursor,
                        15.5,
                        theme.foreground,
                        &theme,
                    ))
                    .into_any_element()
            } else if let Some(rest) = trimmed.strip_prefix("- [ ] ") {
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .py(px(2.))
                    .when(is_active, |this| {
                        this.bg(gpui::rgba(0xffffff06)).rounded(px(4.))
                    })
                    .child(
                        div()
                            .id(("ed-live-chk", i))
                            .w(px(16.))
                            .h(px(16.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(theme.muted_foreground.opacity(0.65))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.note_draft.content =
                                    crate::domain::markdown::toggle_checklist_line(
                                        &this.note_draft.content,
                                        i,
                                    );
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id(("ed-line", i))
                            .flex_1()
                            .cursor_text()
                            .text_size(px(15.))
                            .text_color(theme.foreground)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.note_active_line = i;
                                this.note_select_all_target = None;
                                line_focus.focus(window, cx);
                                cx.notify();
                            }))
                            .child(render_inline_spans_row(
                                rest,
                                cursor,
                                15.,
                                theme.foreground,
                                &theme,
                            )),
                    )
                    .into_any_element()
            } else if let Some(rest) = trimmed
                .strip_prefix("- [x] ")
                .or_else(|| trimmed.strip_prefix("- [X] "))
            {
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .py(px(2.))
                    .when(is_active, |this| {
                        this.bg(gpui::rgba(0xffffff06)).rounded(px(4.))
                    })
                    .child(
                        div()
                            .id(("ed-live-chk", i))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.note_draft.content =
                                    crate::domain::markdown::toggle_checklist_line(
                                        &this.note_draft.content,
                                        i,
                                    );
                                cx.notify();
                            }))
                            .child(icon(
                                "icons/circle-check.svg",
                                px(16.),
                                theme.status_success,
                            )),
                    )
                    .child(
                        div()
                            .id(("ed-line", i))
                            .flex_1()
                            .cursor_text()
                            .text_size(px(15.))
                            .line_through()
                            .text_color(theme.muted_foreground)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.note_active_line = i;
                                this.note_select_all_target = None;
                                line_focus.focus(window, cx);
                                cx.notify();
                            }))
                            .child(render_inline_spans_row(
                                rest,
                                cursor,
                                15.,
                                theme.foreground,
                                &theme,
                            )),
                    )
                    .into_any_element()
            } else if let Some(rest) = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
            {
                div()
                    .id(("ed-line", i))
                    .cursor_text()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .text_size(px(15.))
                    .text_color(theme.foreground.opacity(0.94))
                    .when(is_active, |this| {
                        this.bg(gpui::rgba(0xffffff06)).rounded(px(4.))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.note_active_line = i;
                        this.note_select_all_target = None;
                        line_focus.focus(window, cx);
                        cx.notify();
                    }))
                    .child(div().text_color(theme.muted_foreground).child("•"))
                    .child(render_inline_spans_row(
                        rest,
                        cursor,
                        15.,
                        theme.foreground.opacity(0.94),
                        &theme,
                    ))
                    .into_any_element()
            } else if let Some(rest) = trimmed.strip_prefix("> ") {
                div()
                    .id(("ed-line", i))
                    .cursor_text()
                    .flex()
                    .items_center()
                    .pl(px(12.))
                    .py(px(3.))
                    .border_l_2()
                    .border_color(theme.muted_foreground.opacity(0.6))
                    .italic()
                    .text_size(px(14.5))
                    .text_color(theme.muted_foreground)
                    .when(is_active, |this| {
                        this.bg(gpui::rgba(0xffffff06)).rounded(px(4.))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.note_active_line = i;
                        this.note_select_all_target = None;
                        line_focus.focus(window, cx);
                        cx.notify();
                    }))
                    .child(render_inline_spans_row(
                        rest,
                        cursor,
                        14.5,
                        theme.muted_foreground,
                        &theme,
                    ))
                    .into_any_element()
            } else if trimmed == "---" {
                div()
                    .id(("ed-line", i))
                    .py(px(6.))
                    .cursor_text()
                    .when(is_active, |this| {
                        this.bg(gpui::rgba(0xffffff06)).rounded(px(4.))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.note_active_line = i;
                        this.note_select_all_target = None;
                        line_focus.focus(window, cx);
                        cx.notify();
                    }))
                    .child(div().h(px(1.)).bg(gpui::rgba(0xffffff1a)))
                    .into_any_element()
            } else if trimmed.starts_with("```") {
                in_code_fence = !in_code_fence;
                if !cursor.is_empty() {
                    div()
                        .id(("ed-line", i))
                        .cursor_text()
                        .px(px(10.))
                        .py(px(4.))
                        .rounded(px(6.))
                        .bg(gpui::rgba(0xffffff0c))
                        .text_size(px(12.5))
                        .text_color(theme.status_info)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.note_active_line = i;
                            this.note_select_all_target = None;
                            line_focus.focus(window, cx);
                            cx.notify();
                        }))
                        .child(cursor)
                        .into_any_element()
                } else {
                    div().into_any_element()
                }
            } else if in_code_fence {
                div()
                    .id(("ed-line", i))
                    .cursor_text()
                    .px(px(12.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .bg(gpui::rgba(0xffffff0d))
                    .border_l_2()
                    .border_color(theme.status_info.opacity(0.55))
                    .text_size(px(13.))
                    .text_color(theme.status_info)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.note_active_line = i;
                        this.note_select_all_target = None;
                        line_focus.focus(window, cx);
                        cx.notify();
                    }))
                    .child(format!("{trimmed}{cursor}"))
                    .into_any_element()
            } else if let Some((num, rest)) = parse_numbered_line(trimmed) {
                div()
                    .id(("ed-line", i))
                    .cursor_text()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(15.))
                    .text_color(theme.foreground.opacity(0.94))
                    .when(is_active, |this| {
                        this.bg(gpui::rgba(0xffffff06)).rounded(px(4.))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.note_active_line = i;
                        this.note_select_all_target = None;
                        line_focus.focus(window, cx);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!("{num}.")),
                    )
                    .child(render_inline_spans_row(
                        rest,
                        cursor,
                        15.,
                        theme.foreground.opacity(0.94),
                        &theme,
                    ))
                    .into_any_element()
            } else if trimmed.is_empty() {
                div()
                    .id(("ed-line", i))
                    .cursor_text()
                    .min_h(px(18.))
                    .text_size(px(15.))
                    .text_color(theme.foreground)
                    .when(is_active, |this| {
                        this.bg(gpui::rgba(0xffffff06)).rounded(px(4.))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.note_active_line = i;
                        this.note_select_all_target = None;
                        line_focus.focus(window, cx);
                        cx.notify();
                    }))
                    .child(cursor)
                    .into_any_element()
            } else {
                let is_bold_line =
                    trimmed.starts_with("**") && trimmed.ends_with("**") && trimmed.len() > 4;
                let is_italic_line = !is_bold_line
                    && trimmed.starts_with('*')
                    && trimmed.ends_with('*')
                    && trimmed.len() > 2;
                let is_underline_line =
                    trimmed.starts_with("<u>") && trimmed.ends_with("</u>") && trimmed.len() > 7;
                let is_strike_line =
                    trimmed.starts_with("~~") && trimmed.ends_with("~~") && trimmed.len() > 4;
                let is_highlight_line =
                    trimmed.starts_with("==") && trimmed.ends_with("==") && trimmed.len() > 4;
                let is_inline_code_line =
                    trimmed.starts_with('`') && trimmed.ends_with('`') && trimmed.len() > 2;
                div()
                    .id(("ed-line", i))
                    .cursor_text()
                    .text_size(if is_inline_code_line {
                        px(13.5)
                    } else {
                        px(15.)
                    })
                    .line_height(px(23.))
                    .when(
                        is_active && !is_highlight_line && !is_inline_code_line,
                        |this| this.bg(gpui::rgba(0xffffff06)).rounded(px(4.)),
                    )
                    .when(is_bold_line, |this| this.font_weight(FontWeight::BOLD))
                    .when(is_italic_line, |this| this.italic())
                    .when(is_underline_line, |this| this.underline())
                    .when(is_strike_line, |this| this.line_through())
                    .when(is_highlight_line, |this| {
                        this.px(px(6.))
                            .rounded(px(5.))
                            .bg(theme.status_warning.opacity(0.22))
                    })
                    .when(is_inline_code_line, |this| {
                        this.px(px(6.))
                            .rounded(px(5.))
                            .bg(gpui::rgba(0xffffff12))
                            .text_color(theme.status_info)
                    })
                    .when(!is_inline_code_line, |this| {
                        this.text_color(theme.foreground.opacity(0.93))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.note_active_line = i;
                        this.note_select_all_target = None;
                        line_focus.focus(window, cx);
                        cx.notify();
                    }))
                    .child(render_inline_spans_row(
                        trimmed,
                        cursor,
                        15.,
                        theme.foreground.opacity(0.93),
                        &theme,
                    ))
                    .into_any_element()
            };
            formatted_body = formatted_body.child(line_el);
        }
    }

    let writing_area = div()
        .id("note-ed-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .track_scroll(&app.note_scroll_handle)
        .on_click({
            let cf = app.note_content_focus.clone();
            move |_, window, cx| cf.focus(window, cx)
        })
        .child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .px(px(28.))
                .pt(px(30.))
                .pb(px(140.))
                .child(
                    div()
                        .w(px(720.))
                        .max_w_full()
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        // Borderless title
                        .child(
                            div()
                                .id("note-title-canvas")
                                .track_focus(&app.note_title_focus)
                                .cursor_text()
                                .text_size(px(28.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if draft.title.is_empty() && !title_focused {
                                    theme.muted_foreground.opacity(0.45)
                                } else {
                                    theme.foreground
                                })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.note_select_all_target = None;
                                    title_focus.focus(window, cx);
                                    cx.notify();
                                }))
                                .when(app.note_select_all_target == Some("title"), |this| {
                                    this.bg(gpui::rgba(0x38bdf82e)).rounded(px(6.))
                                })
                                .on_key_down(cx.listener(
                                    |this, ev: &gpui::KeyDownEvent, window, cx| {
                                        let key = ev.keystroke.key.as_str();
                                        let mods = ev.keystroke.modifiers;
                                        if key == "escape" {
                                            return;
                                        }
                                        if mods.control {
                                            match key {
                                                "a" | "A" => {
                                                    cx.stop_propagation();
                                                    this.note_select_all_target = Some("title");
                                                    cx.notify();
                                                    return;
                                                }
                                                "c" | "C" => {
                                                    cx.stop_propagation();
                                                    cx.write_to_clipboard(
                                                        gpui::ClipboardItem::new_string(
                                                            this.note_draft.title.clone(),
                                                        ),
                                                    );
                                                    return;
                                                }
                                                "x" | "X" => {
                                                    cx.stop_propagation();
                                                    cx.write_to_clipboard(
                                                        gpui::ClipboardItem::new_string(
                                                            this.note_draft.title.clone(),
                                                        ),
                                                    );
                                                    this.note_draft.title.clear();
                                                    this.note_select_all_target = None;
                                                    cx.notify();
                                                    return;
                                                }
                                                "s" | "S" => {
                                                    cx.stop_propagation();
                                                    this.save_note_draft(window, cx);
                                                    return;
                                                }
                                                _ => {}
                                            }
                                        }
                                        if key == "enter" {
                                            cx.stop_propagation();
                                            this.note_select_all_target = None;
                                            this.note_content_focus.focus(window, cx);
                                            cx.notify();
                                            return;
                                        }
                                        if this.note_select_all_target == Some("title")
                                            && !mods.control
                                            && !mods.alt
                                        {
                                            this.note_draft.title.clear();
                                            this.note_select_all_target = None;
                                            if key == "backspace" || key == "delete" {
                                                cx.stop_propagation();
                                                cx.notify();
                                                return;
                                            }
                                        }
                                        if apply_key_to_buffer(&mut this.note_draft.title, ev, cx) {
                                            cx.stop_propagation();
                                            cx.notify();
                                        }
                                    },
                                ))
                                .child(title_text),
                        )
                        // Subtle inline tags
                        .child(
                            div()
                                .id("note-tags-canvas")
                                .track_focus(&app.note_tags_focus)
                                .cursor_text()
                                .text_size(px(12.5))
                                .text_color(if draft.tags.is_empty() && !tags_focused {
                                    theme.muted_foreground.opacity(0.5)
                                } else {
                                    theme.status_info
                                })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.note_select_all_target = None;
                                    tags_focus.focus(window, cx);
                                    cx.notify();
                                }))
                                .when(app.note_select_all_target == Some("tags"), |this| {
                                    this.bg(gpui::rgba(0x38bdf82e)).rounded(px(6.))
                                })
                                .on_key_down(cx.listener(
                                    |this, ev: &gpui::KeyDownEvent, window, cx| {
                                        let key = ev.keystroke.key.as_str();
                                        let mods = ev.keystroke.modifiers;
                                        if key == "escape" {
                                            return;
                                        }
                                        if mods.control {
                                            match key {
                                                "a" | "A" => {
                                                    cx.stop_propagation();
                                                    this.note_select_all_target = Some("tags");
                                                    cx.notify();
                                                    return;
                                                }
                                                "c" | "C" => {
                                                    cx.stop_propagation();
                                                    cx.write_to_clipboard(
                                                        gpui::ClipboardItem::new_string(
                                                            this.note_draft.tags.clone(),
                                                        ),
                                                    );
                                                    return;
                                                }
                                                "x" | "X" => {
                                                    cx.stop_propagation();
                                                    cx.write_to_clipboard(
                                                        gpui::ClipboardItem::new_string(
                                                            this.note_draft.tags.clone(),
                                                        ),
                                                    );
                                                    this.note_draft.tags.clear();
                                                    this.note_select_all_target = None;
                                                    cx.notify();
                                                    return;
                                                }
                                                "s" | "S" => {
                                                    cx.stop_propagation();
                                                    this.save_note_draft(window, cx);
                                                    return;
                                                }
                                                _ => {}
                                            }
                                        }
                                        if key == "enter" {
                                            cx.stop_propagation();
                                            this.note_select_all_target = None;
                                            this.note_content_focus.focus(window, cx);
                                            cx.notify();
                                            return;
                                        }
                                        if this.note_select_all_target == Some("tags")
                                            && !mods.control
                                            && !mods.alt
                                        {
                                            this.note_draft.tags.clear();
                                            this.note_select_all_target = None;
                                            if key == "backspace" || key == "delete" {
                                                cx.stop_propagation();
                                                cx.notify();
                                                return;
                                            }
                                        }
                                        if apply_key_to_buffer(&mut this.note_draft.tags, ev, cx) {
                                            cx.stop_propagation();
                                            cx.notify();
                                        }
                                    },
                                ))
                                .child(tags_text),
                        )
                        .child(div().h(px(1.)).my(px(4.)).bg(gpui::rgba(0xffffff10)))
                        // Single unified formatted writing canvas (Android-style live blocks)
                        .child(
                            div()
                                .id("note-body-canvas")
                                .track_focus(&app.note_content_focus)
                                .w_full()
                                .min_h(px(340.))
                                .cursor_text()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.note_select_all_target = None;
                                    content_focus.focus(window, cx);
                                    cx.notify();
                                }))
                                .when(app.note_select_all_target == Some("body"), |this| {
                                    this.bg(gpui::rgba(0x38bdf822)).rounded(px(8.))
                                })
                                .on_key_down(cx.listener(
                                    |this, ev: &gpui::KeyDownEvent, window, cx| {
                                        let key = ev.keystroke.key.as_str();
                                        let mods = ev.keystroke.modifiers;
                                        if key == "escape" {
                                            return;
                                        }
                                        if mods.control {
                                            match key {
                                                "a" | "A" => {
                                                    cx.stop_propagation();
                                                    this.note_select_all_target = Some("body");
                                                    cx.notify();
                                                    return;
                                                }
                                                "c" | "C" => {
                                                    cx.stop_propagation();
                                                    cx.write_to_clipboard(
                                                        gpui::ClipboardItem::new_string(
                                                            this.note_draft.content.clone(),
                                                        ),
                                                    );
                                                    return;
                                                }
                                                "x" | "X" => {
                                                    cx.stop_propagation();
                                                    this.push_note_undo();
                                                    cx.write_to_clipboard(
                                                        gpui::ClipboardItem::new_string(
                                                            this.note_draft.content.clone(),
                                                        ),
                                                    );
                                                    this.note_draft.content.clear();
                                                    this.note_active_line = 0;
                                                    this.note_select_all_target = None;
                                                    cx.notify();
                                                    return;
                                                }
                                                "s" | "S" => {
                                                    cx.stop_propagation();
                                                    this.save_note_draft(window, cx);
                                                    return;
                                                }
                                                "z" | "Z" => {
                                                    cx.stop_propagation();
                                                    this.note_select_all_target = None;
                                                    this.note_undo(cx);
                                                    return;
                                                }
                                                "y" | "Y" => {
                                                    cx.stop_propagation();
                                                    this.note_select_all_target = None;
                                                    this.note_redo(cx);
                                                    return;
                                                }
                                                _ => {}
                                            }
                                        }
                                        if this.note_select_all_target == Some("body")
                                            && !mods.control
                                            && !mods.alt
                                        {
                                            this.push_note_undo();
                                            this.note_draft.content.clear();
                                            this.note_active_line = 0;
                                            this.note_select_all_target = None;
                                            if key == "backspace" || key == "delete" {
                                                cx.stop_propagation();
                                                cx.notify();
                                                return;
                                            }
                                        }
                                        if key == "up" {
                                            cx.stop_propagation();
                                            this.note_move_active_line(-1, cx);
                                            return;
                                        }
                                        if key == "down" {
                                            cx.stop_propagation();
                                            this.note_move_active_line(1, cx);
                                            return;
                                        }
                                        if key == "enter" {
                                            cx.stop_propagation();
                                            this.note_smart_enter(cx);
                                            return;
                                        }
                                        if this.note_edit_active_line(ev, cx) {
                                            cx.stop_propagation();
                                            cx.notify();
                                        }
                                    },
                                ))
                                .child(formatted_body),
                        ),
                ),
        );

    let full_surface = div()
        .id("note-editor-fullscreen")
        .absolute()
        .inset_0()
        .min_h_0()
        .overflow_hidden()
        .flex()
        .flex_col()
        .bg(gpui::rgb(0x0b0b0b))
        .child(top_bar)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(writing_area),
        )
        .child(
            div()
                .id("note-ed-dock-bar")
                .flex_shrink_0()
                .relative()
                .w_full()
                .flex()
                .justify_center()
                .pb(px(18.))
                .pt(px(8.))
                .bg(gpui::rgb(0x0b0b0b))
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(dock),
        );

    full_surface.into_any_element()
}

fn parse_numbered_line(line: &str) -> Option<(usize, &str)> {
    let dot = line.find(". ")?;
    let digits = &line[..dot];
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((digits.parse().ok()?, &line[dot + 2..]))
}

fn render_inline_spans_row(
    text: &str,
    cursor: &str,
    base_size: f32,
    base_color: gpui::Hsla,
    theme: &crate::theme::Theme,
) -> gpui::AnyElement {
    use crate::domain::markdown::{parse_inline_spans, InlineStyle};

    let spans = parse_inline_spans(text);
    if spans.is_empty() {
        return div()
            .text_size(px(base_size))
            .text_color(base_color)
            .child(cursor.to_string())
            .into_any_element();
    }
    if spans.len() == 1 && spans[0].style == InlineStyle::Plain {
        return div()
            .text_size(px(base_size))
            .text_color(base_color)
            .child(format!("{}{cursor}", spans[0].text))
            .into_any_element();
    }

    let mut row = div().flex().flex_wrap().items_center().gap(px(0.));
    for span in spans {
        let el = match span.style {
            InlineStyle::Plain => div()
                .text_size(px(base_size))
                .text_color(base_color)
                .child(span.text),
            InlineStyle::Bold => div()
                .text_size(px(base_size))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.foreground)
                .child(span.text),
            InlineStyle::Italic => div()
                .text_size(px(base_size))
                .italic()
                .text_color(base_color)
                .child(span.text),
            InlineStyle::Underline => div()
                .text_size(px(base_size))
                .underline()
                .text_color(base_color)
                .child(span.text),
            InlineStyle::Strike => div()
                .text_size(px(base_size))
                .line_through()
                .text_color(theme.muted_foreground)
                .child(span.text),
            InlineStyle::Highlight => div()
                .px(px(4.))
                .rounded(px(4.))
                .bg(theme.status_warning.opacity(0.24))
                .text_size(px(base_size))
                .text_color(theme.foreground)
                .child(span.text),
            InlineStyle::Code => div()
                .px(px(5.))
                .py(px(1.))
                .rounded(px(4.))
                .bg(gpui::rgba(0xffffff14))
                .text_size(px((base_size - 1.5).max(11.)))
                .text_color(theme.status_info)
                .child(span.text),
        };
        row = row.child(el);
    }
    if !cursor.is_empty() {
        row = row.child(
            div()
                .text_size(px(base_size))
                .text_color(theme.foreground)
                .child(cursor.to_string()),
        );
    }
    row.into_any_element()
}
