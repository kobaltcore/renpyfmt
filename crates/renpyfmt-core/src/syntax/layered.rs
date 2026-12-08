//! Source syntax for layered image definitions.
use super::{Item, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayeredStatement {
    Image {
        name: Vec<Span>,
        body: Vec<Item>,
    },
    Attribute {
        name: Span,
        clauses: Vec<LayerClause>,
        body: Option<Vec<Item>>,
    },
    Group {
        name: Option<Span>,
        clauses: Vec<LayerClause>,
        body: Option<Vec<Item>>,
    },
    Always {
        clauses: Vec<LayerClause>,
        body: Option<Vec<Item>>,
    },
    Condition {
        branch: ConditionBranch,
        body: Vec<Item>,
    },
    Contents {
        clauses: Vec<LayerClause>,
        atl: Option<Vec<Item>>,
    },
    Pass,
}

impl LayeredStatement {
    pub fn body(&self) -> Option<&[Item]> {
        match self {
            Self::Image { body, .. } | Self::Condition { body, .. } => Some(body),
            Self::Attribute { body, .. } | Self::Group { body, .. } | Self::Always { body, .. } => {
                body.as_deref()
            }
            Self::Contents { atl, .. } => atl.as_deref(),
            Self::Pass => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConditionBranch {
    If(Span),
    Elif(Span),
    Else,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayerClause {
    Property { name: Span, value: PropertyValue },
    Displayable(Span),
    Null(Span),
    ImageAtl,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropertyValue {
    Flag,
    Component(Span),
    Expression(Span),
    When(When),
    Atl,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum When {
    Attribute(Span),
    Group(Box<When>),
    Not(Box<When>),
    And(Box<When>, Box<When>),
    Or(Box<When>, Box<When>),
}
