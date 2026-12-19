/// Lightweight Markdown block representation for offline preview & interactive checklists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MdBlock {
    Heading {
        level: u8,
        text: String,
    },
    Checklist {
        line_index: usize,
        checked: bool,
        text: String,
    },
    Bullet {
        text: String,
    },
    CodeLine {
        text: String,
    },
    Paragraph {
        text: String,
    },
}

pub fn parse_markdown_blocks(content: &str) -> Vec<MdBlock> {
    let mut blocks = Vec::new();
    let mut in_code_fence = false;

    for (idx, line) in content.lines().enumerate() {
        let trimmed = line.trim_end();
        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
            continue;
        }
        if in_code_fence {
            blocks.push(MdBlock::CodeLine {
                text: line.to_string(),
            });
            continue;
        }
        if trimmed.trim().is_empty() {
            continue;
        }
        let content = trimmed.trim_start_matches([' ', '\t']);
        if let Some(rest) = trimmed.strip_prefix("### ") {
            blocks.push(MdBlock::Heading {
                level: 3,
                text: rest.to_string(),
            });
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            blocks.push(MdBlock::Heading {
                level: 2,
                text: rest.to_string(),
            });
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            blocks.push(MdBlock::Heading {
                level: 1,
                text: rest.to_string(),
            });
        } else if let Some(rest) = content.strip_prefix("- [ ] ") {
            blocks.push(MdBlock::Checklist {
                line_index: idx,
                checked: false,
                text: rest.to_string(),
            });
        } else if let Some(rest) = content
            .strip_prefix("- [x] ")
            .or_else(|| content.strip_prefix("- [X] "))
        {
            blocks.push(MdBlock::Checklist {
                line_index: idx,
                checked: true,
                text: rest.to_string(),
            });
        } else if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            blocks.push(MdBlock::Bullet {
                text: rest.to_string(),
            });
        } else {
            blocks.push(MdBlock::Paragraph {
                text: trimmed.to_string(),
            });
        }
    }
    blocks
}

/// Toggles `- [ ] ` <-> `- [x] ` at `target_line` in a Markdown document string.
pub fn toggle_checklist_line(content: &str, target_line: usize) -> String {
    let mut lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    if let Some(line) = lines.get_mut(target_line) {
        let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
        let (indent, rest) = line.split_at(indent_len);
        if let Some(after) = rest.strip_prefix("- [ ] ") {
            *line = format!("{indent}- [x] {after}");
        } else if let Some(after) = rest
            .strip_prefix("- [x] ")
            .or_else(|| rest.strip_prefix("- [X] "))
        {
            *line = format!("{indent}- [ ] {after}");
        }
    }
    lines.join("\n")
}

/// Inline style tokens supported within a single Markdown line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineStyle {
    Plain,
    Bold,
    Italic,
    Underline,
    Strike,
    Highlight,
    Code,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineSpan {
    pub style: InlineStyle,
    pub text: String,
}

/// Linear, Unicode-safe scanner for mixed inline formatting within a single line.
/// Supports `**bold**`, `*italic*`, `<u>underline</u>`, `~~strike~~`, `==highlight==`, and `` `code` ``.
/// Unclosed delimiters are emitted as literal plain text and never panic.
pub fn parse_inline_spans(line: &str) -> Vec<InlineSpan> {
    let mut spans: Vec<InlineSpan> = Vec::new();
    let mut plain = String::new();
    let mut i = 0;

    let flush_plain = |plain: &mut String, spans: &mut Vec<InlineSpan>| {
        if !plain.is_empty() {
            spans.push(InlineSpan {
                style: InlineStyle::Plain,
                text: std::mem::take(plain),
            });
        }
    };

    let patterns: &[(&str, &str, InlineStyle)] = &[
        ("`", "`", InlineStyle::Code),
        ("**", "**", InlineStyle::Bold),
        ("~~", "~~", InlineStyle::Strike),
        ("==", "==", InlineStyle::Highlight),
        ("<u>", "</u>", InlineStyle::Underline),
        ("*", "*", InlineStyle::Italic),
    ];

    while i < line.len() {
        let rest = &line[i..];
        let mut matched = false;

        for &(open, close, style) in patterns {
            if let Some(after_open) = rest.strip_prefix(open) {
                if let Some(close_pos) = after_open.find(close) {
                    if close_pos > 0 {
                        flush_plain(&mut plain, &mut spans);
                        spans.push(InlineSpan {
                            style,
                            text: after_open[..close_pos].to_string(),
                        });
                        i += open.len() + close_pos + close.len();
                        matched = true;
                        break;
                    }
                } else if open == "**" {
                    // Unclosed `**` should be consumed literally so its second `*`
                    // cannot accidentally open an italic span later in the line.
                    plain.push_str("**");
                    i += 2;
                    matched = true;
                    break;
                }
            }
        }

        if !matched {
            if let Some(ch) = rest.chars().next() {
                plain.push(ch);
                i += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    flush_plain(&mut plain, &mut spans);
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_bullets_and_checklists() {
        let doc = "# Title\n- [ ] Buy milk\n- [x] Ship v2\n- Item\nPlain text";
        let blocks = parse_markdown_blocks(doc);
        assert_eq!(blocks.len(), 5);
        assert!(matches!(&blocks[0], MdBlock::Heading { level: 1, .. }));
        assert!(matches!(
            &blocks[1],
            MdBlock::Checklist {
                line_index: 1,
                checked: false,
                ..
            }
        ));
        assert!(matches!(
            &blocks[2],
            MdBlock::Checklist {
                line_index: 2,
                checked: true,
                ..
            }
        ));
    }

    #[test]
    fn toggles_checklist_state_in_place() {
        let doc = "- [ ] A\n- [x] B";
        let updated = toggle_checklist_line(doc, 0);
        assert_eq!(updated, "- [x] A\n- [x] B");
        let reverted = toggle_checklist_line(&updated, 1);
        assert_eq!(reverted, "- [x] A\n- [ ] B");
    }

    #[test]
    fn parses_mixed_inline_spans_in_one_sentence() {
        let spans = parse_inline_spans("Reunião **urgente** às `10:00` e ==hoje==");
        assert_eq!(
            spans,
            vec![
                InlineSpan {
                    style: InlineStyle::Plain,
                    text: "Reunião ".to_string()
                },
                InlineSpan {
                    style: InlineStyle::Bold,
                    text: "urgente".to_string()
                },
                InlineSpan {
                    style: InlineStyle::Plain,
                    text: " às ".to_string()
                },
                InlineSpan {
                    style: InlineStyle::Code,
                    text: "10:00".to_string()
                },
                InlineSpan {
                    style: InlineStyle::Plain,
                    text: " e ".to_string()
                },
                InlineSpan {
                    style: InlineStyle::Highlight,
                    text: "hoje".to_string()
                },
            ]
        );
    }

    #[test]
    fn keeps_unclosed_delimiters_and_unicode_safe() {
        let spans = parse_inline_spans("texto **aberto 🚀 *fim");
        assert_eq!(
            spans,
            vec![InlineSpan {
                style: InlineStyle::Plain,
                text: "texto **aberto 🚀 *fim".to_string()
            }]
        );
    }
}
