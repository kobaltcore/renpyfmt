use renpyfmt_core::syntax::{DeclarationKind, Item, StatementKind};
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
                        result.push(format!(
                            "{keyword}:{}:{}:{}",
                            &source[target.clone()],
                            &source[operator.clone()],
                            &source[expression.clone()]
                        ));
                    }
                    StatementKind::Label { name, body } => {
                        result.push(format!("label:{}", &source[name.clone()]));
                        result.extend(snapshot(source, body));
                        result.push("end label".to_string());
                    }
                    StatementKind::Say { speaker, literal } => result.push(format!(
                        "say:{:?}:{}",
                        speaker.as_ref().map(|span| &source[span.clone()]),
                        &source[literal.clone()]
                    )),
                    StatementKind::Jump { target } => {
                        result.push(format!("jump:{}", &source[target.clone()]));
                    }
                    StatementKind::Return { expression } => result.push(format!(
                        "return:{:?}",
                        expression.as_ref().map(|span| &source[span.clone()])
                    )),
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
