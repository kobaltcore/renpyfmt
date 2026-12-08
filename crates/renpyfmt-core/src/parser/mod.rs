//! A source grammar, independent of Ren'Py runtime AST transformations.
mod atl;
mod custom;
mod flow;
mod init;
mod layered;
mod media;
mod python;
mod screen;
mod testlang;

use crate::Diagnostic;
use crate::custom::Registration;
use crate::lexer::{is_word_continue, is_word_start, lex};
use crate::syntax::{Comment, Document, Item, Span, Statement, StatementKind, Token, TokenKind};

/// Parse the supported subset, retaining all input bytes and source spelling.
pub fn parse(source: &str) -> Result<Document<'_>, Diagnostic> {
    parse_with_custom(source, &[])
}

/// Parse using the creator-defined statements active before this source file.
pub fn parse_with_custom<'a>(
    source: &'a str,
    registrations: &[Registration],
) -> Result<Document<'a>, Diagnostic> {
    let tokens = lex(source)?;
    let lines = logical_lines(source, &tokens)?;
    let mut parser = Parser {
        source,
        lines,
        index: 0,
        has_global_label: false,
        monologue_delimiter: "\n\n",
        registrations,
        preserve_script_indent: false,
    };
    let items = parser.items(0)?;
    Ok(Document {
        source,
        tokens,
        items,
        preserve_script_indent: parser.preserve_script_indent,
    })
}

#[derive(Clone)]
pub(crate) struct Line {
    pub(super) indent: usize,
    pub(super) span: Span,
    pub(super) code: Vec<Token>,
    pub(super) trailing_comment: Option<Comment>,
    pub(super) physical: Span,
}

pub(crate) fn logical_lines(source: &str, tokens: &[Token]) -> Result<Vec<Line>, Diagnostic> {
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
            push_line(
                source,
                &tokens[start_token..index],
                line_start..token.span.end,
                &mut lines,
            );
            start_token = index + 1;
            line_start = token.span.end;
        }
    }
    if let Some((_, offset)) = delimiters.first() {
        return Err(Diagnostic::at(source, *offset, "unclosed delimiter"));
    }
    push_line(
        source,
        &tokens[start_token..],
        line_start..source.len(),
        &mut lines,
    );
    Ok(lines)
}

fn push_line(source: &str, tokens: &[Token], physical: Span, lines: &mut Vec<Line>) {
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
    let indent = source[physical.start..first.span.start]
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
        physical,
    });
}

pub(super) struct Parser<'a> {
    pub(super) source: &'a str,
    pub(super) lines: Vec<Line>,
    pub(super) index: usize,
    pub(super) has_global_label: bool,
    pub(super) monologue_delimiter: &'static str,
    registrations: &'a [Registration],
    preserve_script_indent: bool,
}

impl Parser<'_> {
    pub(super) fn items(&mut self, indent: usize) -> Result<Vec<Item>, Diagnostic> {
        let monologue_delimiter = self.monologue_delimiter;
        let has_global_label = self.has_global_label;
        let items = self.items_with(indent, Self::script_statement);
        self.monologue_delimiter = monologue_delimiter;
        self.has_global_label = has_global_label;
        items
    }

    fn items_with(
        &mut self,
        indent: usize,
        mut parse: impl FnMut(&mut Self, &Line) -> Result<Statement, Diagnostic>,
    ) -> Result<Vec<Item>, Diagnostic> {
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
            let line = line.clone();
            items.push(Item::Statement(parse(self, &line)?));
        }
        Ok(items)
    }

    pub(super) fn nested_items(
        &mut self,
        parent: &Line,
        mut parse: impl FnMut(&mut Self, &Line) -> Result<StatementKind, Diagnostic>,
    ) -> Result<Vec<Item>, Diagnostic> {
        self.index += 1;
        let next = self.lines[self.index..]
            .iter()
            .find(|candidate| !candidate.code.is_empty());
        let Some(next) = next.filter(|candidate| candidate.indent > parent.indent) else {
            return self.error(parent.span.end, "expected a non-empty indented block");
        };
        self.items_with(next.indent, |parser, line| {
            let kind = parse(parser, line)?;
            Ok(line.statement(kind))
        })
    }

    pub(super) fn script_statement(&mut self, line: &Line) -> Result<Statement, Diagnostic> {
        if let Some(kind) = self.custom_statement(line)? {
            return Ok(line.statement(kind));
        }
        if let Some(kind) = self.atl_statement(line)? {
            return Ok(line.statement(kind));
        }
        if let Some(kind) = self.layered_statement(line)? {
            return Ok(line.statement(kind));
        }
        if let Some(kind) = self.test_statement(line)? {
            return Ok(line.statement(kind));
        }
        if let Some(kind) = self.screen_statement(line)? {
            return Ok(line.statement(kind));
        }
        if let Some(kind) = self.init_statement(line)? {
            return Ok(line.statement(kind));
        }
        if let Some(statement) = self.flow_statement(line)? {
            return Ok(statement);
        }
        let statement = self.statement(line)?;
        self.index += 1;
        Ok(statement)
    }

    pub(super) fn statement(&self, line: &Line) -> Result<Statement, Diagnostic> {
        let code = &line.code;
        let first = self.text(&code[0]);
        let kind = match first {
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
                if unsupported_keyword(first) && first != "call" && !media::is_media_keyword(first)
                {
                    return self.error(
                        code[0].span.start,
                        format!("'{first}' statements are not supported yet"),
                    );
                }
                if let Some(media) = self.media_statement(line)? {
                    media
                } else {
                    self.say(code)?
                }
            }
        };
        Ok(line.statement(kind))
    }

    pub(super) fn say(&self, code: &[Token]) -> Result<StatementKind, Diagnostic> {
        if code[0].kind == TokenKind::String && self.say_suffix(code, 1).is_ok() {
            self.validate_dialogue_literal(&code[0])?;
            return Ok(StatementKind::Say {
                speaker: None,
                attributes: None,
                temporary_attributes: None,
                literal: code[0].span.clone(),
                suffix: self.say_suffix(code, 1)?,
            });
        }
        let speaker_end = media::simple_expression_end(self, code, 0, false)?;
        let literal_index = (speaker_end..code.len())
            .find(|index| code[*index].kind == TokenKind::String)
            .ok_or_else(|| {
                Diagnostic::at(self.source, code[0].span.start, "expected dialogue literal")
            })?;
        if literal_index == 0 {
            return self.error(code[0].span.start, "expected dialogue speaker");
        }
        // The reference word scanner consumes the entire potential identifier
        // before checking isidentifier(). A split invalid suffix cannot become
        // an adjacent image attribute (x€ is not speaker x plus attribute €).
        if code[speaker_end - 1].kind == TokenKind::Word
            && code.get(speaker_end).is_some_and(|next| {
                next.span.start == code[speaker_end - 1].span.end
                    && self.text(next).chars().next().is_some_and(|ch| {
                        ch.is_ascii_alphanumeric()
                            || ch == '_'
                            || ('\u{a0}'..='\u{fffd}').contains(&ch)
                    })
            })
        {
            return self.error(
                code[speaker_end].span.start,
                "invalid dialogue speaker name",
            );
        }
        let at = (speaker_end..literal_index).find(|index| self.text(&code[*index]) == "@");
        let attributes_end = at.unwrap_or(literal_index);
        self.validate_say_attributes(&code[speaker_end..attributes_end])?;
        if let Some(at) = at {
            self.validate_say_attributes(&code[at + 1..literal_index])?;
        }
        self.validate_dialogue_literal(&code[literal_index])?;
        Ok(StatementKind::Say {
            speaker: Some(code[0].span.start..code[speaker_end - 1].span.end),
            attributes: if attributes_end > speaker_end {
                Some(self.code_span(&code[speaker_end..attributes_end])?)
            } else {
                None
            },
            temporary_attributes: at
                .map(|at| code[at].span.start..code[literal_index - 1].span.end),
            literal: code[literal_index].span.clone(),
            suffix: self.say_suffix(code, literal_index + 1)?,
        })
    }

    pub(super) fn monologue_parts(&self, token: &Token) -> usize {
        let text = self.text(token);
        if text.starts_with('r') {
            return 1;
        }
        if !(text.starts_with("\"\"\"") || text.starts_with("'''") || text.starts_with("```")) {
            return 1;
        }
        let body = &text[3..text.len() - 3];
        let normalized = body.replace("\r\n", "\n").replace('\r', "\n");
        let normalized = normalized
            .split('\n')
            .map(|line| line.trim_matches(' '))
            .collect::<Vec<_>>()
            .join("\n");
        if self.monologue_delimiter.is_empty() {
            usize::from(!normalized.trim().is_empty())
        } else {
            normalized
                .split(self.monologue_delimiter)
                .filter(|part| !part.trim().is_empty())
                .count()
        }
    }

    fn validate_say_attributes(&self, code: &[Token]) -> Result<(), Diagnostic> {
        let valid_char = |ch: char| {
            ch.is_ascii_alphanumeric()
                || ch == '_'
                || ch == '-'
                || ('\u{a0}'..='\u{fffd}').contains(&ch)
        };
        let mut index = 0;
        while index < code.len() {
            if self.text(&code[index]) == "-" {
                index += 1;
            }
            let Some(token) = code.get(index) else {
                return self.error(
                    code.last().unwrap().span.end,
                    "expected attribute after '-'",
                );
            };
            let start = token.span.start;
            let mut end = token.span.end;
            if !self.text(token).chars().all(valid_char) {
                return self.error(start, "invalid dialogue attribute");
            }
            index += 1;
            while code.get(index).is_some_and(|token| {
                token.span.start == end && self.text(token).chars().all(valid_char)
            }) {
                end = code[index].span.end;
                index += 1;
            }
            if matches!(
                &self.source[start..end],
                "as" | "if"
                    | "in"
                    | "return"
                    | "with"
                    | "while"
                    | "behind"
                    | "at"
                    | "onlayer"
                    | "zorder"
                    | "transform"
            ) {
                return self.error(start, "invalid dialogue attribute");
            }
        }
        Ok(())
    }

    fn say_suffix(&self, code: &[Token], start: usize) -> Result<Option<Span>, Diagnostic> {
        let mut index = start;
        let mut with = false;
        let mut arguments = false;
        while index < code.len() {
            match self.text(&code[index]) {
                "nointeract" => index += 1,
                "id" => {
                    if self.monologue_parts(&code[start - 1]) > 1 {
                        return self.error(
                            code[start - 1].span.start,
                            "monologue mode say statements cannot have an id clause",
                        );
                    }
                    index += 1;
                    if !code.get(index).is_some_and(|token| self.name(token)) {
                        return self
                            .error(code[index - 1].span.end, "expected dialogue identifier");
                    }
                    index += 1;
                }
                "with" => {
                    if with {
                        return self
                            .error(code[index].span.start, "say can only take one with clause");
                    }
                    with = true;
                    index = media::simple_expression_end(self, code, index + 1, true)?;
                }
                "(" => {
                    if arguments {
                        return self.error(
                            code[index].span.start,
                            "say can only take one argument list",
                        );
                    }
                    arguments = true;
                    let end = self.group_end(code, index)?;
                    let span = code[index].span.start..code[end - 1].span.end;
                    self.validate_arguments(&span)?;
                    index = end;
                }
                _ => return self.error(code[index].span.start, "unexpected dialogue clause"),
            }
        }
        Ok(if start < code.len() {
            Some(self.code_span(&code[start..])?)
        } else {
            None
        })
    }

    pub(super) fn group_end(&self, code: &[Token], start: usize) -> Result<usize, Diagnostic> {
        let mut depth = 0usize;
        for (index, token) in code.iter().enumerate().skip(start) {
            match self.text(token) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Ok(index + 1);
                    }
                }
                _ => {}
            }
        }
        self.error(code[start].span.start, "unclosed argument list")
    }

    pub(super) fn label_name(&self, code: &[Token]) -> Result<Span, Diagnostic> {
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

    pub(super) fn validate_dialogue_literal(&self, token: &Token) -> Result<(), Diagnostic> {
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

    pub(super) fn text(&self, token: &Token) -> &str {
        &self.source[token.span.clone()]
    }
    pub(super) fn word(&self, token: &Token) -> bool {
        let mut chars = self.text(token).chars();
        chars.next().is_some_and(is_word_start) && chars.all(is_word_continue)
    }
    pub(super) fn name(&self, token: &Token) -> bool {
        self.word(token)
            && !matches!(
                self.text(token),
                "as" | "if" | "in" | "return" | "with" | "while"
            )
    }
    pub(super) fn error<T>(
        &self,
        offset: usize,
        message: impl Into<String>,
    ) -> Result<T, Diagnostic> {
        Err(Diagnostic::at(self.source, offset, message))
    }
}

impl Line {
    fn statement(&self, kind: StatementKind) -> Statement {
        Statement {
            span: self.span.clone(),
            indent: self.indent,
            kind,
            trailing_comment: self.trailing_comment.clone(),
        }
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
            | "$"
            | "python"
            | "init"
            | "rpy"
            | "translate"
            | "style"
            | "play"
            | "queue"
            | "stop"
            | "voice"
            | "window"
            | "pause"
            | "nvl"
    )
}
