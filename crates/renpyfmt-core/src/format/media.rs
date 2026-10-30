use crate::syntax::media::{Clause, MediaStatement};

pub(super) fn render(source: &str, statement: &MediaStatement) -> String {
    let text = |span: &std::ops::Range<usize>| source[span.clone()].to_string();
    let mut parts = Vec::new();
    match statement {
        MediaStatement::Image { name, expression } => {
            parts.push("image".to_string());
            parts.extend(name.iter().map(text));
            parts.push("=".to_string());
            parts.push(text(expression));
        }
        MediaStatement::Display {
            operation,
            image,
            transition,
        } => {
            parts.push(operation.clone());
            if let Some(image) = image {
                if let Some(keyword) = &image.expression_keyword {
                    parts.push(keyword.clone());
                }
                parts.extend(image.name.iter().map(text));
                if let Some(expression) = &image.expression {
                    parts.push(text(expression));
                }
                append_clauses(source, &image.clauses, &mut parts);
            }
            if let Some(transition) = transition {
                parts.push("with".to_string());
                parts.push(text(transition));
            }
        }
        MediaStatement::Layer {
            camera,
            layer,
            transforms,
        } => {
            parts.push(if *camera { "camera" } else { "show layer" }.to_string());
            if let Some(layer) = layer {
                parts.push(text(layer));
            }
            if !transforms.is_empty() {
                parts.push("at".to_string());
                parts.push(transforms.iter().map(text).collect::<Vec<_>>().join(", "));
            }
        }
        MediaStatement::Audio {
            operation,
            channel,
            file,
            clauses,
        } => {
            parts.push(operation.clone());
            parts.push(text(channel));
            if let Some(file) = file {
                parts.push(text(file));
            }
            append_clauses(source, clauses, &mut parts);
        }
        MediaStatement::Screen {
            operation,
            expression,
            name,
            pass,
            arguments,
            clauses,
        } => {
            parts.push(format!("{operation} screen"));
            if *expression {
                parts.push("expression".to_string());
            }
            let mut target = text(name);
            if *pass {
                target.push_str(" pass");
            }
            if let Some(arguments) = arguments {
                if *pass {
                    target.push(' ');
                }
                target.push_str(&text(arguments));
            }
            parts.push(target);
            append_clauses(source, clauses, &mut parts);
        }
        MediaStatement::Simple {
            keyword,
            expression,
        } => {
            parts.push(keyword.clone());
            if let Some(expression) = expression {
                parts.push(text(expression));
            }
        }
    }
    parts.join(" ")
}

fn append_clauses(source: &str, clauses: &[Clause], parts: &mut Vec<String>) {
    for clause in clauses {
        parts.push(clause.keyword.clone());
        if !clause.values.is_empty() {
            parts.push(
                clause
                    .values
                    .iter()
                    .map(|span| &source[span.clone()])
                    .collect::<Vec<_>>()
                    .join(if clause.comma_separated { ", " } else { " " }),
            );
        }
    }
}
