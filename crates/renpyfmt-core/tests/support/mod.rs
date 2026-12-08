mod media;
use renpyfmt_core::syntax::{Item, StatementKind};
use renpyfmt_core::{format, parse};

pub fn assert_invariants(source: &str) -> String {
    let before = parse(source).expect("input must parse");
    let mut cursor = 0;
    let mut recovered = String::new();
    for token in &before.tokens {
        assert_eq!(token.span.start, cursor, "tokens must cover every byte");
        recovered.push_str(&source[token.span.clone()]);
        cursor = token.span.end;
    }
    assert_eq!(cursor, source.len());
    assert_eq!(
        recovered, source,
        "parsed tokens must reproduce input bytes"
    );
    let formatted = format(source).expect("input must format");
    let after = parse(&formatted).expect("formatted output must parse");
    assert_eq!(
        snapshot(source, &before.items),
        snapshot(&formatted, &after.items),
        "formatting changed statement content, comments, or block ownership"
    );
    assert_eq!(
        format(&formatted).expect("formatted output must format"),
        formatted,
        "formatting must be idempotent"
    );
    formatted
}

fn snapshot(source: &str, items: &[Item]) -> Vec<String> {
    let mut result = Vec::new();
    for item in items {
        match item {
            Item::Comment(comment) => result.push(format!(
                "comment:{}",
                source[comment.span.clone()].trim_end()
            )),
            Item::Statement(statement) => {
                match &statement.kind {
                    StatementKind::Custom { source: span } => {
                        result.push(source[span.clone()].to_owned());
                    }
                    StatementKind::Atl(value) => {
                        result.extend(language_snapshot(source, &statement.span, value.body()))
                    }
                    StatementKind::Layered(value) => {
                        result.extend(language_snapshot(source, &statement.span, value.body()))
                    }
                    StatementKind::Screen(value) => {
                        result.extend(language_snapshot(source, &statement.span, value.body()))
                    }
                    StatementKind::Test(value) => {
                        result.extend(language_snapshot(source, &statement.span, value.body()))
                    }
                    StatementKind::Init(value) => result.extend(init_snapshot(source, value)),
                    StatementKind::Label {
                        name,
                        parameters,
                        hide,
                        body,
                    } => {
                        result.push(format!(
                            "label:{}:{:?}:{hide}",
                            &source[name.clone()],
                            parameters.as_ref().map(|span| &source[span.clone()])
                        ));
                        result.extend(snapshot(source, body));
                        result.push("end label".to_string());
                    }
                    StatementKind::Say {
                        speaker,
                        attributes,
                        temporary_attributes,
                        literal,
                        suffix,
                    } => result.push(format!(
                        "say:{:?}:{:?}:{:?}:{}:{:?}",
                        speaker.as_ref().map(|span| &source[span.clone()]),
                        attributes.as_ref().map(|span| &source[span.clone()]),
                        temporary_attributes
                            .as_ref()
                            .map(|span| &source[span.clone()]),
                        &source[literal.clone()],
                        suffix.as_ref().map(|span| &source[span.clone()])
                    )),
                    StatementKind::Jump { target, expression } => {
                        result.push(format!("jump:{expression}:{}", &source[target.clone()]));
                    }
                    StatementKind::Return { expression } => result.push(format!(
                        "return:{:?}",
                        expression.as_ref().map(|span| &source[span.clone()])
                    )),
                    StatementKind::Flow(flow) => snapshot_flow(source, flow, &mut result),
                    StatementKind::Media(value) => result.push(media::snapshot(source, value)),
                    StatementKind::Pass => result.push("pass".to_string()),
                }
                if let Some(comment) = &statement.trailing_comment {
                    result.push(format!(
                        "trailing:{}",
                        source[comment.span.clone()].trim_end()
                    ));
                }
            }
        }
    }
    result
}

fn language_snapshot(
    source: &str,
    header: &renpyfmt_core::syntax::Span,
    body: Option<&[Item]>,
) -> Vec<String> {
    let mut result = vec![source[header.clone()].to_owned()];
    if let Some(body) = body {
        result.extend(snapshot(source, body));
        result.push("end language block".into());
    }
    result
}

fn snapshot_flow(
    source: &str,
    flow: &renpyfmt_core::syntax::flow::FlowStatement,
    result: &mut Vec<String>,
) {
    use renpyfmt_core::syntax::flow::{FlowStatement, MenuEntry};
    match flow {
        FlowStatement::Call { tail } => result.push(format!("call:{}", &source[tail.clone()])),
        FlowStatement::While { condition, body } => {
            result.push(format!("while:{}", &source[condition.clone()]));
            result.extend(snapshot(source, body));
            result.push("end while".into());
        }
        FlowStatement::Conditional { branches } => {
            for branch in branches {
                for comment in &branch.leading_comments {
                    result.push(format!(
                        "comment:{}",
                        source[comment.span.clone()].trim_end()
                    ));
                }
                result.push(format!(
                    "branch:{}:{:?}",
                    branch.keyword,
                    branch.condition.as_ref().map(|span| &source[span.clone()])
                ));
                if let Some(comment) = &branch.trailing_comment {
                    result.push(format!(
                        "trailing:{}",
                        source[comment.span.clone()].trim_end()
                    ));
                }
                result.extend(snapshot(source, &branch.body));
                result.push("end branch".into());
            }
        }
        FlowStatement::Menu {
            name,
            arguments,
            entries,
            ..
        } => {
            result.push(format!(
                "menu:{:?}:{:?}",
                name.as_ref().map(|span| &source[span.clone()]),
                arguments.as_ref().map(|span| &source[span.clone()])
            ));
            for entry in entries {
                match entry {
                    MenuEntry::Comment(comment) => result.push(format!(
                        "comment:{}",
                        source[comment.span.clone()].trim_end()
                    )),
                    MenuEntry::Caption {
                        say,
                        trailing_comment,
                    } => result.extend(snapshot(
                        source,
                        &[Item::Statement(renpyfmt_core::syntax::Statement {
                            span: 0..0,
                            indent: 0,
                            kind: (**say).clone(),
                            trailing_comment: trailing_comment.clone(),
                        })],
                    )),
                    MenuEntry::Clause {
                        keyword,
                        expression,
                        trailing_comment,
                    } => {
                        result.push(format!("clause:{keyword}:{}", &source[expression.clone()]));
                        if let Some(comment) = trailing_comment {
                            result.push(format!(
                                "trailing:{}",
                                source[comment.span.clone()].trim_end()
                            ));
                        }
                    }
                    MenuEntry::Choice {
                        literal,
                        arguments,
                        condition,
                        trailing_comment,
                        body,
                    } => {
                        result.push(format!(
                            "choice:{}:{:?}:{:?}",
                            &source[literal.clone()],
                            arguments.as_ref().map(|span| &source[span.clone()]),
                            condition.as_ref().map(|span| &source[span.clone()])
                        ));
                        if let Some(comment) = trailing_comment {
                            result.push(format!(
                                "trailing:{}",
                                source[comment.span.clone()].trim_end()
                            ));
                        }
                        result.extend(snapshot(source, body));
                        result.push("end choice".into());
                    }
                }
            }
            result.push("end menu".into());
        }
    }
}

fn init_snapshot(source: &str, value: &renpyfmt_core::syntax::init::InitStatement) -> Vec<String> {
    use renpyfmt_core::syntax::init::{InitStatement, StyleItem, TranslationStringItem};
    let text = |span: &std::ops::Range<usize>| &source[span.clone()];
    match value {
        InitStatement::Declaration {
            kind,
            priority,
            target,
            operator,
            expression,
        } => vec![format!(
            "declaration:{kind:?}:{:?}:{}:{}:{}",
            priority.as_ref().map(text),
            text(target),
            text(operator),
            text(expression)
        )],
        InitStatement::Offset { value } => vec![format!("offset:{}", text(value))],
        InitStatement::Block { header, body } => {
            let mut result = vec![format!("block:{}", text(header))];
            result.extend(snapshot(source, body));
            result.push("end block".into());
            result
        }
        InitStatement::Inline { prefix, child } => {
            let mut result = vec![format!("inline:{}", text(prefix))];
            result.extend(snapshot(source, &[Item::Statement((**child).clone())]));
            result
        }
        InitStatement::Python { header, suite } => vec![format!(
            "python:{}:{}",
            text(header),
            // Final newlines separate the suite from the following script
            // item. They are layout, unlike newlines inside literal tokens.
            suite
                .source_at_indent(source, 0)
                .trim_end_matches(['\r', '\n'])
        )],
        InitStatement::PythonLine { code } => vec![format!("python-line:{}", text(code))],
        InitStatement::Directive { tail } => vec![format!("rpy:{}", text(tail))],
        InitStatement::Style {
            prefix,
            name,
            clauses,
            body,
        } => {
            let mut result = vec![format!("style:{}:{}", text(prefix), text(name))];
            for clause in clauses {
                result.push(style_snapshot(source, clause));
            }
            if let Some(body) = body {
                for item in body {
                    match item {
                        StyleItem::Comment(comment) => {
                            result.push(format!("comment:{}", text(&comment.span).trim_end()))
                        }
                        StyleItem::Line(line) => {
                            for clause in &line.clauses {
                                result.push(style_snapshot(source, clause));
                            }
                            if let Some(comment) = &line.comment {
                                result.push(format!("comment:{}", text(&comment.span).trim_end()));
                            }
                        }
                    }
                }
            }
            result.push("end style".into());
            result
        }
        InitStatement::TranslationStrings { header, body } => {
            let mut result = vec![format!("translation-strings:{}", text(header))];
            for item in body {
                match item {
                    TranslationStringItem::Comment(comment) => {
                        result.push(format!("comment:{}", text(&comment.span).trim_end()))
                    }
                    TranslationStringItem::String {
                        keyword,
                        expression,
                        comment,
                    } => {
                        result.push(format!("{keyword}:{}", text(expression)));
                        if let Some(comment) = comment {
                            result.push(format!("comment:{}", text(&comment.span).trim_end()));
                        }
                    }
                }
            }
            result
        }
    }
}
fn style_snapshot(source: &str, clause: &renpyfmt_core::syntax::init::StyleClause) -> String {
    use renpyfmt_core::syntax::init::StyleClause;
    match clause {
        StyleClause::Clear => "clear".into(),
        StyleClause::Named { keyword, value } => format!("{keyword}:{}", &source[value.clone()]),
        StyleClause::Property { name, value } => format!(
            "property:{}:{}",
            &source[name.clone()],
            &source[value.clone()]
        ),
    }
}
