//! Syntax-first formatting for a deliberately small Ren'Py script subset.
//!
//! Parsing retains original source ranges and every token. Runtime lowering,
//! filesystem access, and identifier rewriting do not belong in this crate.
pub mod diagnostic;
mod format;
mod layout;
pub mod lexer;
pub mod parser;
pub mod syntax;

pub use diagnostic::Diagnostic;
pub use format::format;
pub use parser::parse;
