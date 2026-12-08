//! Static discovery of creator-defined Ren'Py statements.
use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{Expr, ExprCall, Mod, PythonVersion, Stmt, StmtFunctionDef};
use ruff_python_parser::{Mode, ParseOptions};

use crate::Diagnostic;
use crate::custom::{Block, Registration};
use crate::lexer::{decimal_value, is_word_continue, is_word_start, lex};
use crate::parser::{Line, logical_lines};
use crate::syntax::Span;

/// Information established from a script's early Python, in source order.
/// Unresolved registrations can affect any script loaded after this one.
#[derive(Debug, Default)]
pub struct Discovery {
    pub registrations: Vec<Registration>,
    pub unresolved: Vec<Diagnostic>,
}

/// Inspect literal registrations in Ren'Py `python early` suites without
/// evaluating project code.
pub fn discover(source: &str) -> Discovery {
    let mut discovery = Discovery::default();
    if !source.contains("early") || !contains_registration_name(source) {
        return discovery;
    }
    let lines = match lex(source).and_then(|tokens| logical_lines(source, &tokens)) {
        Ok(lines) => lines,
        Err(error) => {
            discovery.unresolved.push(Diagnostic {
                message: format!(
                    "cannot inspect custom statement registrations: {}",
                    error.message
                ),
                ..error
            });
            return discovery;
        }
    };
    let mut index = 0;
    while let Some(header) = lines.get(index) {
        index += 1;
        let Some(early) = python_header(source, header) else {
            continue;
        };
        let start = index;
        // Python suites own all their indented logical lines, even when a
        // physical line within a literal appears to be another script header.
        while lines
            .get(index)
            .is_some_and(|line| line.code.is_empty() || line.indent > header.indent)
        {
            index += 1;
        }
        if !early {
            continue;
        }
        let Some(first) = lines[start..index]
            .iter()
            .find(|line| !line.code.is_empty())
        else {
            continue;
        };
        let begin = physical_start(source, first.span.start);
        let end = lines
            .get(index)
            .map_or(source.len(), |line| physical_start(source, line.span.start));
        if contains_registration_name(&source[begin..end]) {
            discover_suite(source, begin..end, header.indent == 0, &mut discovery);
        }
    }
    discovery
}

fn contains_registration_name(source: &str) -> bool {
    source.contains("register_statement")
        || (source.contains("statements") && source.contains("register"))
}

fn python_header(source: &str, line: &Line) -> Option<bool> {
    let mut words = line
        .code
        .iter()
        .map(|token| &source[token.span.clone()])
        .peekable();
    // Ren'Py permits explicit wrappers around the Python statement. Their
    // priorities and translation language do not change the header's spelling.
    while words.peek() == Some(&"init") {
        words.next();
        while words.peek().is_some_and(|word| {
            word.chars()
                .all(|ch| matches!(ch, '+' | '-') || decimal_value(ch).is_some())
        }) {
            words.next();
        }
    }
    if words.peek() == Some(&"translate") {
        words.next();
        words.next();
    }
    (words.next() == Some("python")).then(|| words.next() == Some("early"))
}

fn physical_start(source: &str, offset: usize) -> usize {
    source[..offset]
        .rfind(['\n', '\r'])
        .map_or(0, |index| index + 1)
}

fn discover_suite(source: &str, span: Span, top_level: bool, discovery: &mut Discovery) {
    // Prefixing a suite preserves indentation and literal bytes for Ruff.
    const PREFIX: &str = "if True:\n";
    let wrapped = format!("{PREFIX}{}", &source[span.clone()]);
    let options = ParseOptions::from(Mode::Module).with_target_version(PythonVersion::PY312);
    let parsed = match ruff_python_parser::parse(&wrapped, options) {
        Ok(parsed) if parsed.has_no_syntax_errors() => parsed,
        Ok(_) | Err(_) => {
            discovery.unresolved.push(Diagnostic::at(
                source,
                span.start,
                "cannot inspect custom statement registrations in this Python suite",
            ));
            return;
        }
    };
    let Mod::Module(module) = parsed.syntax() else {
        unreachable!("discovery parses a Python module");
    };
    let [Stmt::If(wrapper)] = module.body.as_slice() else {
        discovery.unresolved.push(Diagnostic::at(
            source,
            span.start,
            "cannot inspect custom statement registrations in this Python suite",
        ));
        return;
    };
    let mut visitor = IndirectRegistration {
        source,
        begin: span.start,
        prefix: PREFIX.len(),
        discovery,
    };
    for stmt in &wrapper.body {
        if top_level
            && let Stmt::Expr(stmt) = stmt
            && let Expr::Call(call) = stmt.value.as_ref()
            && is_registrar(&call.func)
        {
            match literal_registration(call, &wrapper.body) {
                Ok(registration) => visitor.discovery.registrations.push(registration),
                Err(message) => visitor.report(call.range_start.into(), message),
            }
            // Arguments can contain an additional registration call.
            visitor.visit_arguments(&call.arguments);
        } else {
            visitor.visit_stmt(stmt);
        }
    }
}

fn literal_registration(call: &ExprCall, body: &[Stmt]) -> Result<Registration, &'static str> {
    let arguments = &call.arguments;
    if arguments
        .args
        .iter()
        .any(|arg| matches!(arg, Expr::Starred(_)))
        || arguments
            .keywords
            .iter()
            .any(|keyword| keyword.arg.is_none())
    {
        return Err("cannot discover a custom statement registration with unpacked arguments");
    }

    let Some(Expr::StringLiteral(name)) = arguments.find_argument_value("name", 0) else {
        return Err("cannot discover a custom statement registration with a computed name");
    };
    let words: Vec<_> = name.value.to_str().split_whitespace().collect();
    if words.is_empty() {
        return Err("cannot pass through a registration that replaces the default dialogue parser");
    }
    if !words.iter().all(|word| {
        let mut chars = word.chars();
        *word == "$" || (chars.next().is_some_and(is_word_start) && chars.all(is_word_continue))
    }) {
        return Err("invalid custom statement registration name");
    }

    // `block` is the eighth positional parameter of Ren'Py's register API.
    let block = match arguments.find_argument_value("block", 7) {
        None => Block::Forbidden,
        Some(Expr::BooleanLiteral(value)) => {
            if value.value {
                Block::Required
            } else {
                Block::Forbidden
            }
        }
        Some(Expr::StringLiteral(value)) => match value.value.to_str() {
            "script" | "atl" => Block::Required,
            "possible" | "script-possible" | "atl-possible" => Block::Optional,
            _ => return Err("unknown block mode in custom statement registration"),
        },
        _ => {
            return Err(
                "cannot discover a custom statement registration with a computed block mode",
            );
        }
    };

    if let Some(Expr::Name(callback)) = arguments.find_argument_value("parse", 1)
        && body.iter().any(|stmt| {
            matches!(stmt, Stmt::FunctionDef(function) if function.name.as_str() == callback.id.as_str()
                && advances_statement_lexer(function))
        })
    {
        return Err("custom statement parse callback moves the statement lexer; its source extent cannot be discovered");
    }

    Ok(Registration {
        name: words.join(" "),
        block,
    })
}

fn is_name(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Name(value) if value.id.as_str() == name)
}

fn is_module_attribute(expr: &Expr, module: &str) -> bool {
    matches!(expr, Expr::Attribute(value) if value.attr.as_str() == module && is_name(&value.value, "renpy"))
}

fn is_registrar(expr: &Expr) -> bool {
    matches!(expr, Expr::Attribute(value) if
        (value.attr.as_str() == "register_statement" && is_name(&value.value, "renpy"))
        || (value.attr.as_str() == "register" && is_module_attribute(&value.value, "statements")))
}

struct IndirectRegistration<'a> {
    source: &'a str,
    begin: usize,
    prefix: usize,
    discovery: &'a mut Discovery,
}

impl IndirectRegistration<'_> {
    fn report(&mut self, offset: usize, message: &'static str) {
        self.discovery.unresolved.push(Diagnostic::at(
            self.source,
            self.begin + offset.saturating_sub(self.prefix),
            message,
        ));
    }
}

impl<'a> Visitor<'a> for IndirectRegistration<'_> {
    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Attribute(attribute) = expr
            && is_registrar(expr)
        {
            self.report(
                attribute.range.start().into(),
                "cannot discover a nested, conditional, or indirect custom statement registration",
            );
        }
        walk_expr(self, expr);
    }

    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::ImportFrom(import) = stmt
            && import.level == 0
            && let Some(module) = &import.module
            && import.names.iter().any(|alias| {
                matches!(
                    (module.as_str(), alias.name.as_str()),
                    ("renpy", "register_statement") | ("renpy.statements", "register")
                )
            })
        {
            self.report(
                import.range.start().into(),
                "cannot discover custom statement registrations through an imported alias",
            );
        }
        walk_stmt(self, stmt);
    }
}

fn advances_statement_lexer(function: &StmtFunctionDef) -> bool {
    let Some(first) = function
        .parameters
        .posonlyargs
        .first()
        .or_else(|| function.parameters.args.first())
    else {
        return false;
    };
    let mut scan = LexerMovement {
        lexer: first.parameter.name.as_str(),
        found: false,
    };
    scan.visit_body(&function.body);
    scan.found
}

struct LexerMovement<'a> {
    lexer: &'a str,
    found: bool,
}

impl<'a> Visitor<'a> for LexerMovement<'_> {
    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Attribute(value) = expr
            && is_name(&value.value, self.lexer)
            && matches!(value.attr.as_str(), "advance" | "unadvance")
        {
            self.found = true;
        }
        if !self.found {
            walk_expr(self, expr);
        }
    }
}
