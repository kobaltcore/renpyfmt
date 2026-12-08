//! Source forms of built-in Screen Language 2 statements.
use super::{Item, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenStatement {
    Definition {
        version: Option<Span>,
        name: Span,
        parameters: Option<Span>,
        properties: Vec<ScreenProperty>,
        body: Vec<Item>,
    },
    Displayable(ScreenDisplayable),
    Has(ScreenDisplayable),
    Use {
        target: Span,
        expression: bool,
        pass: bool,
        arguments: Option<Span>,
        properties: Vec<ScreenProperty>,
        body: Option<Vec<Item>>,
    },
    Conditional {
        branch: ScreenBranch,
        condition: Option<Span>,
        body: Vec<Item>,
    },
    For {
        pattern: Span,
        index: Option<Span>,
        iterable: Span,
        body: Vec<Item>,
    },
    Default {
        name: Span,
        value: Span,
    },
    Properties(Vec<ScreenProperty>),
    Transform {
        properties: Vec<ScreenProperty>,
        body: Vec<Item>,
    },
    Docstring(Span),
    Pass,
    Break,
    Continue,
    Transclude,
}

impl ScreenStatement {
    pub fn body(&self) -> Option<&[Item]> {
        match self {
            Self::Definition { body, .. }
            | Self::Conditional { body, .. }
            | Self::For { body, .. }
            | Self::Transform { body, .. } => Some(body),
            Self::Use { body, .. }
            | Self::Displayable(ScreenDisplayable { body, .. })
            | Self::Has(ScreenDisplayable { body, .. }) => body.as_deref(),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenDisplayable {
    pub name: Span,
    pub arguments: Vec<Span>,
    pub properties: Vec<ScreenProperty>,
    pub body: Option<Vec<Item>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenBranch {
    If,
    ShowIf,
    Elif,
    Else,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenProperty {
    Keyword { name: Span, value: Span },
    Tag(Span),
    Alias(Span),
    Atl,
}
