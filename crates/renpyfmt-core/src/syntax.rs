//! Source-preserving syntax for the supported script-language subset.
use std::ops::Range;

/// A UTF-8 byte range in the original source.
pub type Span = Range<usize>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Whitespace,
    Newline,
    Continuation,
    Comment,
    Word,
    String,
    Symbol,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

#[derive(Debug)]
pub struct Document<'a> {
    pub source: &'a str,
    /// Contiguous, non-overlapping ranges covering every input byte.
    pub tokens: Vec<Token>,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Statement(Statement),
    Comment(Comment),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    pub span: Span,
    pub kind: StatementKind,
    pub trailing_comment: Option<Comment>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclarationKind {
    Define,
    Default,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatementKind {
    Declaration {
        kind: DeclarationKind,
        target: Span,
        operator: Span,
        expression: Span,
    },
    Label {
        name: Span,
        body: Vec<Item>,
    },
    Say {
        speaker: Option<Span>,
        literal: Span,
    },
    Jump {
        target: Span,
    },
    Return {
        expression: Option<Span>,
    },
    Pass,
}
