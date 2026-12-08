//! Validation of the Python embedded in Ren'Py 8.6.2 scripts.
use std::ops::Range;

use ruff_python_ast::statement_visitor::{StatementVisitor, walk_stmt};
use ruff_python_ast::{Mod, PythonVersion, Stmt};
use ruff_python_parser::{Mode, ParseOptions};

use super::Parser;
use crate::Diagnostic;
use crate::lexer::lex;
use crate::syntax::{Span, Token, TokenKind};

impl Parser<'_> {
    pub(super) fn validate_expression(&self, span: &Span) -> Result<(), Diagnostic> {
        let source = &self.source[span.clone()];
        // The SDK joins multiline expressions before compiling them, including
        // parameter defaults whose enclosing signature parentheses are outside
        // the expression span.
        if source.contains(['\n', '\r']) {
            let expression = format!("(\n{source}\n)");
            self.validate_python(&expression, span, 2, Mode::Expression, false)
        } else {
            self.validate_python(source, span, 0, Mode::Expression, false)
        }
    }

    pub(super) fn validate_python(
        &self,
        source: &str,
        span: &Span,
        prefix: usize,
        mode: Mode,
        hidden: bool,
    ) -> Result<(), Diagnostic> {
        let options = ParseOptions::from(mode).with_target_version(PythonVersion::PY312);
        let report_offset =
            |position: usize| span.start + position.saturating_sub(prefix).min(span.len());
        let parsed = match ruff_python_parser::parse(source, options.clone()) {
            Ok(parsed) => parsed,
            Err(original) => {
                // Ren'Py also retries Python syntax after applying its legacy
                // token fixes. Only validation sees the transformed text.
                if legacy_python(source).is_some_and(|adjusted| {
                    ruff_python_parser::parse(&adjusted, options).is_ok_and(|parsed| {
                        parsed.has_no_syntax_errors()
                            && statement_context_error(parsed.syntax(), hidden).is_none()
                    })
                }) {
                    return Ok(());
                }
                return self.error(
                    report_offset(usize::from(original.location.start())),
                    format!("invalid Python source: {original}"),
                );
            }
        };
        if let Some(error) = parsed.unsupported_syntax_errors().first() {
            return self.error(
                report_offset(usize::from(error.range.start())),
                error.to_string(),
            );
        }
        if let Some((position, message)) = statement_context_error(parsed.syntax(), hidden) {
            return self.error(report_offset(position), message);
        }
        Ok(())
    }
}

fn statement_context_error(syntax: &Mod, hidden: bool) -> Option<(usize, &'static str)> {
    let Mod::Module(module) = syntax else {
        return None;
    };
    let mut context = StatementContext {
        in_function: hidden,
        in_loop: false,
        error: None,
    };
    context.visit_body(&module.body);
    context.error
}

struct StatementContext {
    in_function: bool,
    in_loop: bool,
    error: Option<(usize, &'static str)>,
}

impl StatementContext {
    fn scoped_body(&mut self, body: &[Stmt], in_function: bool) {
        let mut scope = Self {
            in_function,
            in_loop: false,
            error: None,
        };
        scope.visit_body(body);
        self.error = scope.error;
    }

    fn loop_body(&mut self, body: &[Stmt], orelse: &[Stmt]) {
        let previous = std::mem::replace(&mut self.in_loop, true);
        self.visit_body(body);
        self.in_loop = previous;
        self.visit_body(orelse);
    }
}

impl<'a> StatementVisitor<'a> for StatementContext {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if self.error.is_some() {
            return;
        }
        match stmt {
            Stmt::Return(node) if !self.in_function => {
                self.error = Some((node.range.start().into(), "'return' outside function"));
            }
            Stmt::Break(node) if !self.in_loop => {
                self.error = Some((node.range.start().into(), "'break' outside loop"));
            }
            Stmt::Continue(node) if !self.in_loop => {
                self.error = Some((node.range.start().into(), "'continue' outside loop"));
            }
            Stmt::FunctionDef(node) => self.scoped_body(&node.body, true),
            Stmt::ClassDef(node) => self.scoped_body(&node.body, false),
            Stmt::For(node) => self.loop_body(&node.body, &node.orelse),
            Stmt::While(node) => self.loop_body(&node.body, &node.orelse),
            _ => walk_stmt(self, stmt),
        }
    }
}

fn legacy_python(source: &str) -> Option<String> {
    let tokens = lex(source).ok()?;
    let mut edits = Vec::new();
    let mut line = Vec::new();
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate() {
        let text = &source[token.span.clone()];
        match token.kind {
            TokenKind::Newline if depth == 0 => {
                legacy_statement(source, &line, &mut edits);
                line.clear();
                continue;
            }
            TokenKind::Whitespace
            | TokenKind::Comment
            | TokenKind::Continuation
            | TokenKind::Newline => continue,
            _ => {}
        }
        let next = tokens.get(index + 1);
        match text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            "<" if next.is_some_and(|next| {
                next.span.start == token.span.end && &source[next.span.clone()] == ">"
            }) =>
            {
                edits.push((token.span.start..token.span.end + 1, "!="));
            }
            "0" if next.is_some_and(|next| {
                next.span.start == token.span.end
                    && source[next.span.clone()]
                        .as_bytes()
                        .first()
                        .is_some_and(|byte| matches!(byte, b'0'..=b'7'))
            }) && (index == 0
                || !adjacent_number_prefix(source, &tokens[index - 1], token)) =>
            {
                edits.push((token.span.end..token.span.end, "o"));
            }
            _ if token.kind == TokenKind::String
                && text.starts_with('`')
                && !text.starts_with("```") =>
            {
                edits.push((token.span.start..token.span.start + 1, "repr("));
                edits.push((token.span.end - 1..token.span.end, ")"));
            }
            _ => {}
        }
        line.push(token);
    }
    legacy_statement(source, &line, &mut edits);

    if edits.is_empty() {
        return None;
    }
    edits.sort_by_key(|(span, _)| (span.start, span.end));
    let mut adjusted = String::new();
    let mut offset = 0;
    for (span, replacement) in edits {
        if span.start < offset {
            continue;
        }
        adjusted.push_str(&source[offset..span.start]);
        adjusted.push_str(replacement);
        offset = span.end;
    }
    adjusted.push_str(&source[offset..]);
    Some(adjusted)
}

fn adjacent_number_prefix(source: &str, previous: &Token, zero: &Token) -> bool {
    previous.span.end == zero.span.start
        && (previous.kind == TokenKind::Word
            || source[previous.span.clone()]
                .bytes()
                .any(|byte| byte.is_ascii_digit() || byte == b'.'))
}

fn legacy_statement(source: &str, code: &[&Token], edits: &mut Vec<(Range<usize>, &'static str)>) {
    let text = |token: &Token| &source[token.span.clone()];
    match code {
        [first, second, ..] if text(first) == "print" && text(second) != "(" => {
            let end = if text(second) == ">"
                && code
                    .get(2)
                    .is_some_and(|third| text(third) == ">" && third.span.start == second.span.end)
            {
                code[2].span.end
            } else {
                first.span.end
            };
            edits.push((first.span.start..end, "0,"));
        }
        [first, exception, comma, rest @ ..]
            if text(first) == "raise"
                && exception.kind == TokenKind::Word
                && text(comma) == ","
                && !rest.is_empty() =>
        {
            let last = rest.last().unwrap().span.end;
            edits.push((comma.span.clone(), "("));
            edits.push((last..last, ")"));
        }
        _ => {}
    }
}
