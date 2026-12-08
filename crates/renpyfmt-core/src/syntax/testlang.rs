//! Built-in test language, including selectors and source-order clauses.
use super::{Item, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestStatement {
    Suite {
        name: Span,
        body: Vec<Item>,
    },
    Case {
        name: Span,
        body: Vec<Item>,
    },
    Hook {
        kind: HookKind,
        body: Vec<Item>,
    },
    Branch {
        kind: BranchKind,
        condition: Option<Condition>,
        body: Vec<Item>,
    },
    While {
        condition: Condition,
        body: Vec<Item>,
    },
    For {
        pattern: Span,
        iterable: Span,
        body: Vec<Item>,
    },
    Property {
        kind: PropertyKind,
        value: Span,
    },
    Parameter {
        names: Vec<Span>,
        values: Span,
    },
    Action {
        kind: ActionKind,
        operand: Option<Span>,
        clauses: Vec<ActionClause>,
        wait: Option<Wait>,
    },
    Drag {
        from: Vec<ActionClause>,
        to: Vec<ActionClause>,
    },
    Assert {
        condition: Condition,
        clauses: Vec<ActionClause>,
    },
    Exit,
    Break,
    Continue,
    Pass,
}

impl TestStatement {
    pub fn body(&self) -> Option<&[Item]> {
        match self {
            Self::Suite { body, .. }
            | Self::Case { body, .. }
            | Self::Hook { body, .. }
            | Self::Branch { body, .. }
            | Self::While { body, .. }
            | Self::For { body, .. } => Some(body),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum HookKind {
    Setup,
    BeforeSuite,
    BeforeCase,
    AfterCase,
    AfterSuite,
    Teardown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchKind {
    If,
    Elif,
    Else,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyKind {
    Xfail,
    Enabled,
    Only,
    Description,
    Depth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Advance,
    Click,
    Keysym,
    Move,
    Pause,
    Run,
    Scroll,
    Skip,
    Type,
    Screenshot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionClause {
    Button(Span),
    Steps(Span),
    Position(Span),
    Always,
    Amount(Span),
    Fast,
    Selector(Selector),
    Timeout(Span),
    Xfail(Span),
    MaxPixelDifference(Span),
    Crop(Span),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wait {
    Until {
        condition: Condition,
        timeout: Option<Span>,
    },
    Repeat {
        count: Span,
        timeout: Option<Span>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition {
    Literal(bool),
    Eval(Span),
    Label(Span),
    Selector(Selector),
    Group(Box<Self>),
    Not(Box<Self>),
    And(Box<Self>, Box<Self>),
    Or(Box<Self>, Box<Self>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selector {
    pub clauses: Vec<SelectorClause>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectorClause {
    Screen(Span),
    Id(Span),
    Layer(Span),
    Focused,
    Raw,
    Text(Span),
    Expression(Span),
    Pattern(Span),
}
