use crate::layout::Layout;
use crate::syntax::init::{InitStatement, StyleClause, StyleItem, TranslationStringItem};
use crate::syntax::{Comment, DeclarationKind, Item};

pub(super) fn render(
    source: &str,
    statement: &InitStatement,
    comment: Option<&Comment>,
    indent: usize,
    layout: &mut Layout,
) {
    let text = |span: &std::ops::Range<usize>| &source[span.clone()];
    match statement {
        InitStatement::Declaration {
            kind,
            priority,
            target,
            operator,
            expression,
        } => {
            let keyword = if *kind == DeclarationKind::Define {
                "define"
            } else {
                "default"
            };
            let priority = priority
                .as_ref()
                .map(|span| format!(" {}", text(span)))
                .unwrap_or_default();
            line(
                source,
                &format!(
                    "{keyword}{priority} {} {} {}",
                    text(target),
                    text(operator),
                    text(expression)
                ),
                comment,
                indent,
                layout,
            );
        }
        InitStatement::Offset { value } => line(
            source,
            &format!("init offset = {}", text(value)),
            comment,
            indent,
            layout,
        ),
        InitStatement::Block { header, body } => {
            line(source, text(header), comment, indent, layout);
            super::format_items(source, body, indent + 4, layout);
        }
        InitStatement::Inline { prefix, child } => {
            let mut child = (**child).clone();
            child.trailing_comment = comment.cloned();
            let mut temporary = Layout::default();
            temporary.preserve_script_indent = layout.preserve_script_indent;
            super::format_items(source, &[Item::Statement(child)], indent, &mut temporary);
            let mut output = temporary.finish();
            output.insert_str(indent, &format!("{} ", text(prefix)));
            layout.raw(&output);
        }
        InitStatement::Python { header, suite } => {
            line(source, text(header), comment, indent, layout);
            let output = suite.source_at_indent(source, indent + 4);
            // The final suite newline is a script boundary. Normalize it so
            // a CR followed by the printer's LF cannot accidentally collapse
            // a requested blank line into a single CRLF on the first pass.
            layout.raw(output.trim_end_matches(['\r', '\n']));
            layout.raw("\n");
        }
        InitStatement::PythonLine { code } => line(
            source,
            &format!("$ {}", text(code)),
            comment,
            indent,
            layout,
        ),
        InitStatement::Directive { tail } => line(
            source,
            &format!("rpy {}", text(tail)),
            comment,
            indent,
            layout,
        ),
        InitStatement::Style {
            prefix,
            name,
            clauses,
            body,
        } => {
            let mut header = format!("{} {}", text(prefix), text(name));
            for clause in clauses {
                header.push(' ');
                header.push_str(&style_clause(source, clause));
            }
            if body.is_some() {
                header.push(':');
            }
            line(source, &header, comment, indent, layout);
            if let Some(body) = body {
                for item in body {
                    match item {
                        StyleItem::Comment(comment) => line(
                            source,
                            text(&comment.span).trim_end(),
                            None,
                            indent + 4,
                            layout,
                        ),
                        StyleItem::Line(style) => {
                            let text = style
                                .clauses
                                .iter()
                                .map(|clause| style_clause(source, clause))
                                .collect::<Vec<_>>()
                                .join(" ");
                            line(source, &text, style.comment.as_ref(), indent + 4, layout);
                        }
                    }
                }
            }
        }
        InitStatement::TranslationStrings { header, body } => {
            line(source, text(header), comment, indent, layout);
            for item in body {
                match item {
                    TranslationStringItem::Comment(comment) => line(
                        source,
                        text(&comment.span).trim_end(),
                        None,
                        indent + 4,
                        layout,
                    ),
                    TranslationStringItem::String {
                        keyword,
                        expression,
                        comment,
                    } => line(
                        source,
                        &format!("{keyword} {}", text(expression)),
                        comment.as_ref(),
                        indent + 4,
                        layout,
                    ),
                }
            }
        }
    }
}

fn style_clause(source: &str, clause: &StyleClause) -> String {
    match clause {
        StyleClause::Clear => "clear".into(),
        StyleClause::Named { keyword, value } => format!("{keyword} {}", &source[value.clone()]),
        StyleClause::Property { name, value } => {
            format!("{} {}", &source[name.clone()], &source[value.clone()])
        }
    }
}

fn line(source: &str, text: &str, comment: Option<&Comment>, indent: usize, layout: &mut Layout) {
    let text = match comment {
        Some(comment) => format!("{text}  {}", source[comment.span.clone()].trim_end()),
        None => text.into(),
    };
    layout.line(indent, &text);
}
