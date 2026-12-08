//! Animation and Transformation Language, before runtime block merging.
use super::media::MediaStatement;
use super::{Item, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AtlStatement {
    Transform {
        priority: Option<Span>,
        name: Span,
        parameters: Option<Span>,
        body: Vec<Item>,
    },
    Image {
        name: Vec<Span>,
        body: Vec<Item>,
    },
    Display {
        header: MediaStatement,
        body: Vec<Item>,
    },
    Commands {
        commands: Vec<AtlCommand>,
        body: Option<Vec<Item>>,
    },
    InterpolationLine(Vec<AtlClause>),
}

impl AtlStatement {
    pub fn body(&self) -> Option<&[Item]> {
        match self {
            Self::Transform { body, .. }
            | Self::Image { body, .. }
            | Self::Display { body, .. } => Some(body),
            Self::Commands { body, .. } => body.as_deref(),
            Self::InterpolationLine(_) => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AtlCommand {
    Repeat(Option<Span>),
    Block,
    Contains(Option<Span>),
    Parallel,
    Choice(Option<Span>),
    On(Vec<Span>),
    Time(Span),
    Function(Span),
    Event(Span),
    Pass,
    Animation,
    Interpolate {
        warper: Option<Warper>,
        clauses: Vec<AtlClause>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Warper {
    Named { name: Span, duration: Span },
    Function { function: Span, duration: Span },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AtlClause {
    Pass,
    Revolution {
        clockwise: bool,
    },
    Circles(Span),
    Property {
        name: Span,
        value: Span,
        knots: Vec<Span>,
    },
    Expression {
        value: Span,
        transition: Option<Span>,
    },
}
