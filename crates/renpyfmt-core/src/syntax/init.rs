//! Initialization, Python, style, and translation source syntax.
use super::{Comment, DeclarationKind, Item, Span, Statement};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PythonSuite {
    pub span: Span,
    pub indent: usize,
    /// Literal ranges protect their physical continuation lines from reindentation.
    pub literals: Vec<Span>,
}

impl PythonSuite {
    /// Adjust only Python's structural indentation, never literal contents.
    pub fn source_at_indent(&self, source: &str, indent: usize) -> String {
        let mut output = String::new();
        let mut offset = self.span.start;
        for line in physical_lines(&source[self.span.clone()]) {
            let protected = self
                .literals
                .iter()
                .any(|literal| literal.start < offset && offset < literal.end);
            if protected {
                output.push_str(line);
            } else if line.trim().is_empty() {
                output.push_str(if line.ends_with("\r\n") {
                    "\r\n"
                } else if line.ends_with('\n') {
                    "\n"
                } else if line.ends_with('\r') {
                    "\r"
                } else {
                    ""
                });
            } else {
                output.push_str(&" ".repeat(indent));
                output.push_str(line.strip_prefix(&" ".repeat(self.indent)).unwrap_or(line));
            }
            offset += line.len();
        }
        output
    }
}

fn physical_lines(source: &str) -> Vec<&str> {
    let bytes = source.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index < bytes.len() {
        if matches!(bytes[index], b'\r' | b'\n') {
            if bytes[index] == b'\r' && bytes.get(index + 1) == Some(&b'\n') {
                index += 1;
            }
            index += 1;
            lines.push(&source[start..index]);
            start = index;
        } else {
            index += 1;
        }
    }
    if start < source.len() {
        lines.push(&source[start..]);
    }
    lines
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StyleClause {
    Clear,
    Named { keyword: String, value: Span },
    Property { name: Span, value: Span },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleLine {
    pub clauses: Vec<StyleClause>,
    pub comment: Option<Comment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StyleItem {
    Line(StyleLine),
    Comment(Comment),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TranslationStringItem {
    String {
        keyword: String,
        expression: Span,
        comment: Option<Comment>,
    },
    Comment(Comment),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InitStatement {
    Declaration {
        kind: DeclarationKind,
        priority: Option<Span>,
        target: Span,
        operator: Span,
        expression: Span,
    },
    Offset {
        value: Span,
    },
    Block {
        header: Span,
        body: Vec<Item>,
    },
    Inline {
        prefix: Span,
        child: Box<Statement>,
    },
    Python {
        header: Span,
        suite: PythonSuite,
    },
    PythonLine {
        code: Span,
    },
    Directive {
        tail: Span,
    },
    Style {
        prefix: Span,
        name: Span,
        clauses: Vec<StyleClause>,
        body: Option<Vec<StyleItem>>,
    },
    TranslationStrings {
        header: Span,
        body: Vec<TranslationStringItem>,
    },
}
