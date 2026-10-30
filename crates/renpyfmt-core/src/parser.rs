//! A source grammar, independent of Ren'Py runtime AST transformations.
use crate::Diagnostic;
use crate::lexer::{is_word_continue, is_word_start, lex};
use crate::syntax::{
    Comment, DeclarationKind, Document, Item, Span, Statement, StatementKind, Token, TokenKind,
};

/// Parse the supported subset, retaining all input bytes and source spelling.
pub fn parse(source: &str) -> Result<Document<'_>, Diagnostic> {
    let tokens = lex(source)?;
    let lines = logical_lines(source, &tokens)?;
    let mut parser = Parser {
        source,
        lines,
        index: 0,
        has_global_label: false,
    };
    let items = parser.items(0)?;
    Ok(Document {
        source,
        tokens,
        items,
    })
}

struct Line {
    indent: usize,
    span: Span,
    code: Vec<Token>,
    trailing_comment: Option<Comment>,
}

fn logical_lines(source: &str, tokens: &[Token]) -> Result<Vec<Line>, Diagnostic> {
    let mut lines = Vec::new();
    let mut start_token = 0;
    let mut line_start = 0;
    let mut delimiters: Vec<(&str, usize)> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let text = &source[token.span.clone()];
        if token.kind == TokenKind::Symbol {
            match text {
                "(" | "[" | "{" => delimiters.push((text, token.span.start)),
                ")" | "]" | "}" => {
                    let expected = match text {
                        ")" => "(",
                        "]" => "[",
                        _ => "{",
                    };
                    if delimiters.pop().map(|(open, _)| open) != Some(expected) {
                        return Err(Diagnostic::at(
                            source,
                            token.span.start,
                            "unmatched closing delimiter",
                        ));
                    }
                }
                _ => {}
            }
        }
        if token.kind == TokenKind::Newline && delimiters.is_empty() {
            push_line(source, &tokens[start_token..index], line_start, &mut lines);
            start_token = index + 1;
            line_start = token.span.end;
        }
    }
    if let Some((_, offset)) = delimiters.first() {
        return Err(Diagnostic::at(source, *offset, "unclosed delimiter"));
    }
    push_line(source, &tokens[start_token..], line_start, &mut lines);
    Ok(lines)
}

fn push_line(source: &str, tokens: &[Token], line_start: usize, lines: &mut Vec<Line>) {
    let code: Vec<_> = tokens
        .iter()
        .filter(|token| {
            !matches!(
                token.kind,
                TokenKind::Whitespace
                    | TokenKind::Newline
                    | TokenKind::Continuation
                    | TokenKind::Comment
            )
        })
        .cloned()
        .collect();
    let first = code
        .first()
        .or_else(|| tokens.iter().find(|token| token.kind == TokenKind::Comment));
    let Some(first) = first else {
        return;
    };
    let indent = source[line_start..first.span.start]
        .trim_start_matches('\u{feff}')
        .chars()
        .take_while(|ch| *ch == ' ')
        .count();
    let end = code.last().map_or(first.span.end, |token| token.span.end);
    let trailing_comment = tokens
        .iter()
        .rev()
        .find(|token| token.kind == TokenKind::Comment && token.span.start >= end)
        .map(|token| Comment {
            span: token.span.clone(),
        });
    let span = first.span.start..end;
    lines.push(Line {
        indent,
        span,
        code,
        trailing_comment,
    });
}

struct Parser<'a> {
    source: &'a str,
    lines: Vec<Line>,
    index: usize,
    has_global_label: bool,
}

impl Parser<'_> {
    fn items(&mut self, indent: usize) -> Result<Vec<Item>, Diagnostic> {
        let mut items = Vec::new();
        while let Some(line) = self.lines.get(self.index) {
            if line.code.is_empty() {
                // Comments do not affect Ren'Py indentation. Keep a comment with
                // this block if another statement follows in it; for a final
                // comment use its own indentation to choose the enclosing block.
                let next_indent = self.lines[self.index + 1..]
                    .iter()
                    .find(|line| !line.code.is_empty())
                    .map(|line| line.indent);
                if indent > 0
                    && line.indent < indent
                    && next_indent.is_none_or(|next| next < indent)
                {
                    break;
                }
                items.push(Item::Comment(Comment {
                    span: line.span.clone(),
                }));
                self.index += 1;
                continue;
            }
            if line.indent < indent {
                break;
            }
            if line.indent > indent {
                return Err(Diagnostic::at(
                    self.source,
                    line.span.start,
                    "unexpected indentation",
                ));
            }
            let mut statement = self.statement(line)?;
            self.index += 1;
            if let StatementKind::Label { name, body } = &mut statement.kind {
                if !self.source[name.clone()].starts_with('.') {
                    self.has_global_label = true;
                }
                let next_code_indent = self.lines[self.index..]
                    .iter()
                    .find(|line| !line.code.is_empty())
                    .map(|line| line.indent);
                let comment_indent = self.lines.get(self.index).map(|line| line.indent);
                let body_indent = next_code_indent
                    .filter(|next| *next > indent)
                    .or_else(|| comment_indent.filter(|next| *next > indent));
                if let Some(body_indent) = body_indent {
                    *body = self.items(body_indent)?;
                }
            }
            items.push(Item::Statement(statement));
        }
        Ok(items)
    }

    fn statement(&self, line: &Line) -> Result<Statement, Diagnostic> {
        let code = &line.code;
        let first = self.text(&code[0]);
        let kind = match first {
            "define" | "default" => self.declaration(code, first)?,
            "label" => {
                let colon = code.last().unwrap();
                if self.text(colon) != ":" {
                    return self.error(
                        code[0].span.start,
                        "expected ':' after label name; label parameters are not supported",
                    );
                }
                let name_tokens = &code[1..code.len() - 1];
                let name = self.label_name(name_tokens)?;
                StatementKind::Label {
                    name,
                    body: Vec::new(),
                }
            }
            "jump" => {
                if code
                    .get(1)
                    .is_some_and(|token| self.text(token) == "expression")
                {
                    return self.error(code[1].span.start, "jump expression is not supported yet");
                }
                StatementKind::Jump {
                    target: self.label_name(&code[1..])?,
                }
            }
            "return" => {
                let expression = code
                    .get(1)
                    .map(|token| token.span.start..code.last().unwrap().span.end);
                if let Some(expression) = &expression {
                    self.validate_expression(expression)?;
                }
                StatementKind::Return { expression }
            }
            "pass" => {
                if code.len() != 1 {
                    return self.error(code[1].span.start, "unexpected text after pass");
                }
                StatementKind::Pass
            }
            _ => {
                if unsupported_keyword(first) {
                    return self.error(
                        code[0].span.start,
                        format!("'{first}' statements are not supported yet"),
                    );
                }
                self.say(code)?
            }
        };
        Ok(Statement {
            span: line.span.clone(),
            kind,
            trailing_comment: line.trailing_comment.clone(),
        })
    }

    fn declaration(&self, code: &[Token], keyword: &str) -> Result<StatementKind, Diagnostic> {
        let mut index = 1;
        if code.get(index).is_none_or(|token| !self.word(token)) {
            return self.error(
                code[0].span.end,
                "expected declaration target; declaration priorities are not supported",
            );
        }
        let start = code[index].span.start;
        index += 1;
        while code.get(index).is_some_and(|token| self.text(token) == ".") {
            index += 1;
            if code.get(index).is_none_or(|token| !self.word(token)) {
                return self.error(code[index - 1].span.end, "expected name after '.'");
            }
            index += 1;
        }
        let target = start..code[index - 1].span.end;
        let operator_start = index;
        if keyword == "define"
            && code
                .get(index)
                .is_some_and(|token| matches!(self.text(token), "+" | "|"))
        {
            index += 1;
        }
        if code.get(index).is_none_or(|token| self.text(token) != "=") {
            return self.error(
                code.get(index).map_or(target.end, |token| token.span.start),
                "expected '=' after declaration target; indexed targets are not supported",
            );
        }
        if index != operator_start && code[index - 1].span.end != code[index].span.start {
            return self.error(
                code[index].span.start,
                "assignment operator must not contain whitespace",
            );
        }
        let operator = code[operator_start].span.start..code[index].span.end;
        index += 1;
        let Some(first_expr) = code.get(index) else {
            return self.error(operator.end, "expected Python expression");
        };
        let expression = first_expr.span.start..code.last().unwrap().span.end;
        self.validate_expression(&expression)?;
        Ok(StatementKind::Declaration {
            kind: if keyword == "define" {
                DeclarationKind::Define
            } else {
                DeclarationKind::Default
            },
            target,
            operator,
            expression,
        })
    }

    fn say(&self, code: &[Token]) -> Result<StatementKind, Diagnostic> {
        if code.len() == 1 && code[0].kind == TokenKind::String {
            self.validate_dialogue_literal(&code[0])?;
            return Ok(StatementKind::Say {
                speaker: None,
                literal: code[0].span.clone(),
            });
        }
        let Some(literal) = code.last().filter(|token| token.kind == TokenKind::String) else {
            return self.error(code[0].span.start, "unsupported or invalid statement");
        };
        let speaker_tokens = &code[..code.len() - 1];
        if speaker_tokens.is_empty()
            || !speaker_tokens.iter().enumerate().all(|(index, token)| {
                if index % 2 == 0 {
                    self.name(token)
                } else {
                    self.text(token) == "."
                }
            })
            || speaker_tokens.len().is_multiple_of(2)
        {
            return self.error(
                code[0].span.start,
                "only named-speaker or narrator dialogue without clauses is supported",
            );
        }
        if speaker_tokens.last().unwrap().span.end == literal.span.start {
            return self.error(
                literal.span.start,
                "expected whitespace before dialogue literal",
            );
        }
        self.validate_dialogue_literal(literal)?;
        Ok(StatementKind::Say {
            speaker: Some(speaker_tokens[0].span.start..speaker_tokens.last().unwrap().span.end),
            literal: literal.span.clone(),
        })
    }

    fn label_name(&self, code: &[Token]) -> Result<Span, Diagnostic> {
        let valid = match code {
            [name] => self.name(name),
            [dot, name] => self.text(dot) == "." && self.name(name) && self.has_global_label,
            [global, dot, local] => self.name(global) && self.text(dot) == "." && self.name(local),
            _ => false,
        };
        if !valid {
            return self.error(code.first().map_or(0, |token| token.span.start), "expected a global or local label name; local names require a preceding global label");
        }
        Ok(code[0].span.start..code.last().unwrap().span.end)
    }

    fn validate_dialogue_literal(&self, token: &Token) -> Result<(), Diagnostic> {
        let text = self.text(token);
        let first = text.chars().next().unwrap();
        if !matches!(first, '\'' | '"' | '`' | 'r') {
            return self.error(
                token.span.start,
                "dialogue literals only support Ren'Py's lowercase r prefix",
            );
        }
        Ok(())
    }

    fn validate_expression(&self, span: &Span) -> Result<(), Diagnostic> {
        ruff_python_parser::parse_expression(&self.source[span.clone()])
            .map(|_| ())
            .map_err(|error| {
                Diagnostic::at(
                    self.source,
                    span.start + usize::from(error.location.start()),
                    format!("invalid Python expression: {error}"),
                )
            })
    }
    fn text(&self, token: &Token) -> &str {
        &self.source[token.span.clone()]
    }
    fn word(&self, token: &Token) -> bool {
        let mut chars = self.text(token).chars();
        chars.next().is_some_and(is_word_start) && chars.all(is_word_continue)
    }
    fn name(&self, token: &Token) -> bool {
        self.word(token)
            && !matches!(
                self.text(token),
                "as" | "if" | "in" | "return" | "with" | "while"
            )
    }
    fn error<T>(&self, offset: usize, message: impl Into<String>) -> Result<T, Diagnostic> {
        Err(Diagnostic::at(self.source, offset, message))
    }
}

fn unsupported_keyword(keyword: &str) -> bool {
    matches!(
        keyword,
        "if" | "elif"
            | "else"
            | "IF"
            | "ELIF"
            | "ELSE"
            | "while"
            | "menu"
            | "call"
            | "scene"
            | "show"
            | "camera"
            | "hide"
            | "with"
            | "image"
            | "transform"
            | "$"
            | "python"
            | "init"
            | "rpy"
            | "screen"
            | "testcase"
            | "testsuite"
            | "translate"
            | "style"
            | "layeredimage"
            | "play"
            | "queue"
            | "stop"
            | "voice"
            | "window"
            | "pause"
            | "nvl"
            | "extend"
    )
}
