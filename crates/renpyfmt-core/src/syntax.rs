//! Source-preserving syntax for Ren'Py source constructs.
pub mod atl;
pub mod flow;
pub mod init;
pub mod layered;
pub mod media;
pub mod screen;
pub mod testlang;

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
    pub(crate) preserve_script_indent: bool,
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
    pub indent: usize,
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
    Custom {
        source: Span,
    },
    Atl(atl::AtlStatement),
    Layered(layered::LayeredStatement),
    Init(init::InitStatement),
    Flow(flow::FlowStatement),
    Media(media::MediaStatement),
    Screen(screen::ScreenStatement),
    Test(testlang::TestStatement),
    Label {
        name: Span,
        parameters: Option<Span>,
        hide: bool,
        body: Vec<Item>,
    },
    Say {
        speaker: Option<Span>,
        attributes: Option<Span>,
        temporary_attributes: Option<Span>,
        literal: Span,
        suffix: Option<Span>,
    },
    Jump {
        target: Span,
        expression: bool,
    },
    Return {
        expression: Option<Span>,
    },
    Pass,
}
