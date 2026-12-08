//! Script control flow retained before runtime lowering.
use super::{Comment, Item, Span, StatementKind};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    pub keyword: String,
    pub condition: Option<Span>,
    pub leading_comments: Vec<Comment>,
    pub trailing_comment: Option<Comment>,
    pub body: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlowStatement {
    Conditional {
        branches: Vec<Branch>,
    },
    While {
        condition: Span,
        body: Vec<Item>,
    },
    Menu {
        name: Option<Span>,
        arguments: Option<Span>,
        indent: usize,
        entries: Vec<MenuEntry>,
    },
    Call {
        tail: Span,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    Comment(Comment),
    Caption {
        say: Box<StatementKind>,
        trailing_comment: Option<Comment>,
    },
    Choice {
        literal: Span,
        arguments: Option<Span>,
        condition: Option<Span>,
        trailing_comment: Option<Comment>,
        body: Vec<Item>,
    },
    Clause {
        keyword: String,
        expression: Span,
        trailing_comment: Option<Comment>,
    },
}
