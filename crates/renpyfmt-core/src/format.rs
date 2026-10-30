use crate::Diagnostic;
use crate::layout::Layout;
use crate::parser::parse;
use crate::syntax::{DeclarationKind, Item, StatementKind};

/// Formats a supported Ren'Py script without changing literal or Python spelling.
///
/// Unsupported or invalid syntax returns a diagnostic before any output is
/// produced. Filesystem handling belongs to the caller.
pub fn format(source: &str) -> Result<String, Diagnostic> {
    let document = parse(source)?;
    let mut layout = Layout::default();
    format_items(source, &document.items, 0, &mut layout);
    Ok(layout.finish())
}

fn format_items(source: &str, items: &[Item], depth: usize, layout: &mut Layout) {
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
                layout.line(depth, source[comment.span.clone()].trim_end());
            }
            Item::Statement(statement) => {
                let is_label = matches!(statement.kind, StatementKind::Label { .. });
                if !follows_comment && (previous_was_label || is_label) {
                    layout.blank_line();
                }

                let mut text = match &statement.kind {
                    StatementKind::Declaration {
                        kind,
                        target,
                        operator,
                        expression,
                    } => {
                        let keyword = match kind {
                            DeclarationKind::Define => "define",
                            DeclarationKind::Default => "default",
                        };
                        format!(
                            "{keyword} {} {} {}",
                            &source[target.clone()],
                            &source[operator.clone()],
                            &source[expression.clone()]
                        )
                    }
                    StatementKind::Label { name, .. } => {
                        format!("label {}:", &source[name.clone()])
                    }
                    StatementKind::Say { speaker, literal } => match speaker {
                        Some(speaker) => {
                            format!("{} {}", &source[speaker.clone()], &source[literal.clone()])
                        }
                        None => source[literal.clone()].to_string(),
                    },
                    StatementKind::Jump { target } => {
                        format!("jump {}", &source[target.clone()])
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
                layout.line(depth, &text);

                if let StatementKind::Label { body, .. } = &statement.kind {
                    format_items(source, body, depth + 1, layout);
                }
                previous_was_label = is_label;
            }
        }
    }
}
