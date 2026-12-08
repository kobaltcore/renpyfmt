mod flow;
mod init;
mod media;

use crate::Diagnostic;
use crate::custom::Registration;
use crate::layout::Layout;
use crate::parser::parse_with_custom;
use crate::syntax::{Item, StatementKind};

/// Formats a supported Ren'Py script without changing literal or Python spelling.
///
/// Unsupported or invalid syntax returns a diagnostic before any output is
/// produced. Filesystem handling belongs to the caller.
pub fn format(source: &str) -> Result<String, Diagnostic> {
    format_with_custom(source, &[])
}

/// Format with creator-defined statements copied from their original source ranges.
pub fn format_with_custom(
    source: &str,
    registrations: &[Registration],
) -> Result<String, Diagnostic> {
    let document = parse_with_custom(source, registrations)?;
    let mut layout = Layout::default();
    layout.preserve_script_indent = document.preserve_script_indent;
    format_items(source, &document.items, 0, &mut layout);
    Ok(layout.finish())
}

pub(super) fn format_items(source: &str, items: &[Item], indent: usize, layout: &mut Layout) {
    let indent = if layout.preserve_script_indent {
        items
            .iter()
            .find_map(|item| match item {
                Item::Statement(statement) => Some(statement.indent),
                Item::Comment(_) => None,
            })
            .unwrap_or(indent)
    } else {
        indent
    };
    let mut previous_was_label = false;
    for (index, item) in items.iter().enumerate() {
        let follows_comment = index > 0 && matches!(&items[index - 1], Item::Comment(_));
        match item {
            Item::Comment(comment) => {
                let introduces_label = !follows_comment
                    && items[index + 1..]
                        .iter()
                        .find_map(|item| match item {
                            Item::Statement(statement) => {
                                Some(matches!(statement.kind, StatementKind::Label { .. }))
                            }
                            Item::Comment(_) => None,
                        })
                        .unwrap_or(false);
                if !follows_comment && (previous_was_label || introduces_label) {
                    layout.blank_line();
                }
                layout.line(indent, source[comment.span.clone()].trim_end());
            }
            Item::Statement(statement) => {
                let is_label = matches!(statement.kind, StatementKind::Label { .. });
                if !follows_comment && (previous_was_label || is_label) {
                    layout.blank_line();
                }

                let mut body = None;
                let mut text = match &statement.kind {
                    StatementKind::Custom { source: span } => {
                        layout.raw(&source[span.clone()]);
                        previous_was_label = false;
                        continue;
                    }
                    StatementKind::Atl(value) => {
                        body = value.body();
                        source[statement.span.clone()].to_owned()
                    }
                    StatementKind::Layered(value) => {
                        body = value.body();
                        source[statement.span.clone()].to_owned()
                    }
                    StatementKind::Screen(value) => {
                        body = value.body();
                        source[statement.span.clone()].to_owned()
                    }
                    StatementKind::Test(value) => {
                        body = value.body();
                        source[statement.span.clone()].to_owned()
                    }
                    StatementKind::Init(value) => {
                        init::render(
                            source,
                            value,
                            statement.trailing_comment.as_ref(),
                            indent,
                            layout,
                        );
                        previous_was_label = false;
                        continue;
                    }
                    StatementKind::Label {
                        name,
                        parameters,
                        hide,
                        body: items,
                    } => {
                        body = Some(items);
                        format!(
                            "label {}{}{}:",
                            &source[name.clone()],
                            parameters
                                .as_ref()
                                .map(|span| &source[span.clone()])
                                .unwrap_or(""),
                            if *hide { " hide" } else { "" }
                        )
                    }
                    StatementKind::Flow(flow) => {
                        flow::render(
                            source,
                            flow,
                            statement.trailing_comment.as_ref(),
                            indent,
                            layout,
                        );
                        previous_was_label = false;
                        continue;
                    }
                    StatementKind::Media(media) => media::render(source, media),
                    StatementKind::Say {
                        speaker,
                        attributes,
                        temporary_attributes,
                        literal,
                        suffix,
                    } => {
                        let mut text = match speaker {
                            Some(speaker) => {
                                format!("{} {}", &source[speaker.clone()], &source[literal.clone()])
                            }
                            None => source[literal.clone()].to_string(),
                        };
                        if let Some(speaker) = speaker {
                            text = source[speaker.clone()].to_string();
                            if let Some(attributes) = attributes {
                                text.push(' ');
                                text.push_str(&source[attributes.clone()]);
                            }
                            if let Some(temporary) = temporary_attributes {
                                text.push(' ');
                                text.push_str(&source[temporary.clone()]);
                            }
                            text.push(' ');
                            text.push_str(&source[literal.clone()]);
                        }
                        if let Some(suffix) = suffix {
                            text.push(' ');
                            text.push_str(&source[suffix.clone()]);
                        }
                        text
                    }
                    StatementKind::Jump { target, expression } => {
                        format!(
                            "jump {}{}",
                            if *expression { "expression " } else { "" },
                            &source[target.clone()]
                        )
                    }
                    StatementKind::Return { expression } => match expression {
                        Some(expression) => format!("return {}", &source[expression.clone()]),
                        None => "return".to_string(),
                    },
                    StatementKind::Pass => "pass".to_string(),
                };

                if let Some(comment) = &statement.trailing_comment {
                    text.push_str("  ");
                    text.push_str(source[comment.span.clone()].trim_end());
                }
                layout.line(indent, &text);
                if matches!(&statement.kind, StatementKind::Say { .. }) {
                    layout.blank_line();
                }

                if let Some(body) = body {
                    format_items(source, body, indent + 4, layout);
                }
                previous_was_label = is_label;
            }
        }
    }
}
