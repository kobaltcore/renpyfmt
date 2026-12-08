//! Creator-defined statement registrations shared by discovery and parsing.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registration {
    pub name: String,
    pub block: Block,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Forbidden,
    Required,
    Optional,
}
