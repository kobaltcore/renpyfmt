//! Syntax-first formatting for standard Ren'Py script statements.
//!
//! Includes ATL, Screen Language 2, layered images, and test language.
//! Embedded Python retains its source spelling. Project-defined syntax is
//! outside the supported grammar.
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
