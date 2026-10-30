use super::format_items;
use crate::layout::Layout;
use crate::syntax::flow::{FlowStatement, MenuEntry};
use crate::syntax::{Comment, Item, Statement};

fn line(source: &str, text: &str, comment: Option<&Comment>, depth: usize, layout: &mut Layout) {
    let text = match comment {
        Some(comment) => format!("{text}  {}", source[comment.span.clone()].trim_end()),
        None => text.to_string(),
    };
    layout.line(depth, &text);
}

pub(super) fn render(
    source: &str,
    flow: &FlowStatement,
    comment: Option<&Comment>,
    depth: usize,
    layout: &mut Layout,
) {
    match flow {
        FlowStatement::Conditional { branches } => {
            for branch in branches {
                for comment in &branch.leading_comments {
                    line(source, &source[comment.span.clone()], None, depth, layout);
                }
                let text = match &branch.condition {
                    Some(condition) => {
                        format!("{} {}:", branch.keyword, &source[condition.clone()])
                    }
                    None => format!("{}:", branch.keyword),
                };
                line(
                    source,
                    &text,
                    branch.trailing_comment.as_ref(),
                    depth,
                    layout,
                );
                format_items(source, &branch.body, depth + 1, layout);
            }
        }
        FlowStatement::While { condition, body } => {
            line(
                source,
                &format!("while {}:", &source[condition.clone()]),
                comment,
                depth,
                layout,
            );
            format_items(source, body, depth + 1, layout);
        }
        FlowStatement::Call { tail } => line(
            source,
            &format!("call {}", &source[tail.clone()]),
            comment,
            depth,
            layout,
        ),
        FlowStatement::Menu {
            name,
            arguments,
            entries,
        } => {
            let mut header = "menu".to_string();
            if let Some(name) = name {
                header.push(' ');
                header.push_str(&source[name.clone()]);
            }
            if let Some(arguments) = arguments {
                header.push_str(&source[arguments.clone()]);
            }
            header.push(':');
            line(source, &header, comment, depth, layout);
            for entry in entries {
                match entry {
                    MenuEntry::Comment(comment) => line(
                        source,
                        source[comment.span.clone()].trim_end(),
                        None,
                        depth + 1,
                        layout,
                    ),
                    MenuEntry::Caption {
                        say,
                        trailing_comment,
                    } => {
                        let statement = Statement {
                            span: 0..0,
                            kind: (**say).clone(),
                            trailing_comment: trailing_comment.clone(),
                        };
                        format_items(source, &[Item::Statement(statement)], depth + 1, layout);
                    }
                    MenuEntry::Clause {
                        keyword,
                        expression,
                        trailing_comment,
                    } => line(
                        source,
                        &format!("{keyword} {}", &source[expression.clone()]),
                        trailing_comment.as_ref(),
                        depth + 1,
                        layout,
                    ),
                    MenuEntry::Choice {
                        literal,
                        arguments,
                        condition,
                        trailing_comment,
                        body,
                    } => {
                        let mut header = source[literal.clone()].to_string();
                        if let Some(arguments) = arguments {
                            header.push_str(&source[arguments.clone()]);
                        }
                        if let Some(condition) = condition {
                            header.push_str(" if ");
                            header.push_str(&source[condition.clone()]);
                        }
                        header.push(':');
                        line(
                            source,
                            &header,
                            trailing_comment.as_ref(),
                            depth + 1,
                            layout,
                        );
                        format_items(source, body, depth + 2, layout);
                    }
                }
            }
        }
    }
}
