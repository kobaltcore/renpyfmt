//! Syntax-first formatting for standard Ren'Py script statements.
//!
//! Custom statements, ATL, screen definitions, layered images, and test-language
//! bodies are deferred. Embedded Python retains its source spelling.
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
