use renpyfmt_core::syntax::media::{Clause, MediaStatement};

pub(super) fn snapshot(source: &str, statement: &MediaStatement) -> String {
    let text = |span: &std::ops::Range<usize>| &source[span.clone()];
    match statement {
        MediaStatement::Image { name, expression } => format!(
            "image:{:?}:{}",
            name.iter().map(text).collect::<Vec<_>>(),
            text(expression)
        ),
        MediaStatement::Display {
            operation,
            image,
            transition,
        } => format!(
            "{operation}:{:?}:{:?}",
            image.as_ref().map(|image| (
                image.expression_keyword.as_deref(),
                image.name.iter().map(text).collect::<Vec<_>>(),
                image.expression.as_ref().map(text),
                clauses(source, &image.clauses)
            )),
            transition.as_ref().map(text)
        ),
        MediaStatement::Layer {
            camera,
            layer,
            transforms,
        } => format!(
            "layer:{camera}:{:?}:{:?}",
            layer.as_ref().map(text),
            transforms.iter().map(text).collect::<Vec<_>>()
        ),
        MediaStatement::Audio {
            operation,
            channel,
            file,
            clauses: values,
        } => format!(
            "{operation}:{}:{:?}:{:?}",
            text(channel),
            file.as_ref().map(text),
            clauses(source, values)
        ),
        MediaStatement::Screen {
            operation,
            expression,
            name,
            pass,
            arguments,
            clauses: values,
        } => format!(
            "{operation} screen:{expression}:{}:{pass}:{:?}:{:?}",
            text(name),
            arguments.as_ref().map(text),
            clauses(source, values)
        ),
        MediaStatement::Simple {
            keyword,
            expression,
        } => format!("{keyword}:{:?}", expression.as_ref().map(text)),
    }
}

fn clauses<'a>(source: &'a str, clauses: &'a [Clause]) -> Vec<(&'a str, bool, Vec<&'a str>)> {
    clauses
        .iter()
        .map(|clause| {
            (
                clause.keyword.as_str(),
                clause.comma_separated,
                clause
                    .values
                    .iter()
                    .map(|span| &source[span.clone()])
                    .collect(),
            )
        })
        .collect()
}
