//! Built-in display, audio, and interaction statements, before runtime lowering.
use super::Span;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaStatement {
    Image {
        name: Vec<Span>,
        expression: Span,
    },
    Display {
        operation: String,
        image: Option<ImageSpecifier>,
        transition: Option<Span>,
    },
    Layer {
        camera: bool,
        layer: Option<Span>,
        transforms: Vec<Span>,
    },
    Audio {
        operation: String,
        channel: Span,
        file: Option<Span>,
        clauses: Vec<Clause>,
    },
    Screen {
        operation: String,
        expression: bool,
        name: Span,
        pass: bool,
        arguments: Option<Span>,
        clauses: Vec<Clause>,
    },
    Simple {
        keyword: String,
        expression: Option<Span>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageSpecifier {
    pub expression_keyword: Option<String>,
    pub name: Vec<Span>,
    pub expression: Option<Span>,
    pub clauses: Vec<Clause>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clause {
    pub keyword: String,
    pub values: Vec<Span>,
    pub comma_separated: bool,
}
