//! Syntax-first formatting for standard Ren'Py script statements.
//!
//! Includes ATL, Screen Language 2, layered images, and test language.
//! Embedded Python retains its source spelling. Known creator-defined
//! statements retain their source bytes.
//!
//! Parsing retains original source ranges and every token. Runtime lowering,
//! filesystem access, and identifier rewriting do not belong in this crate.
pub mod custom;
pub mod diagnostic;
pub mod discovery;
mod format;
mod layout;
pub mod lexer;
pub mod parser;
pub mod syntax;

pub use diagnostic::Diagnostic;
pub use format::{format, format_with_custom};
pub use parser::{parse, parse_with_custom};
