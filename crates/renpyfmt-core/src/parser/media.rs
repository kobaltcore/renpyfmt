//! Built-in statement grammar from Ren'Py's parser.py and common statement parsers.
use super::{Line, Parser};
use crate::Diagnostic;
use crate::syntax::media::{Clause, ImageSpecifier, MediaStatement};
use crate::syntax::{Span, StatementKind, Token, TokenKind};

pub(super) fn is_media_keyword(first: &str) -> bool {
    matches!(
        first,
        "scene"
            | "show"
            | "hide"
            | "camera"
            | "with"
            | "image"
            | "play"
            | "queue"
            | "stop"
            | "voice"
            | "window"
            | "pause"
            | "nvl"
    )
}

/// Shared Ren'Py expression boundary grammar; `operators=false` is say_expression.
pub(super) fn simple_expression_end(
    parser: &Parser<'_>,
    tokens: &[Token],
    start: usize,
    operators: bool,
) -> Result<usize, Diagnostic> {
    let mut cursor = Cursor {
        parser,
        tokens,
        index: start,
    };
    cursor.expression(false, operators)?;
    Ok(cursor.index)
}

pub(super) fn image_component_end(
    parser: &Parser<'_>,
    tokens: &[Token],
    start: usize,
) -> Result<Option<usize>, Diagnostic> {
    let mut cursor = Cursor {
        parser,
        tokens,
        index: start,
    };
    Ok(cursor.image_component()?.map(|_| cursor.index))
}

impl Parser<'_> {
    pub(super) fn atl_image_name(&self, tokens: &[Token]) -> Result<Vec<Span>, Diagnostic> {
        let mut cursor = Cursor {
            parser: self,
            tokens,
            index: 1,
        };
        let name = cursor.image_name()?;
        cursor.finish()?;
        Ok(name)
    }

    pub(super) fn atl_display_header(
        &self,
        tokens: &[Token],
    ) -> Result<MediaStatement, Diagnostic> {
        let mut cursor = Cursor {
            parser: self,
            tokens,
            index: 0,
        };
        let header = match (cursor.peek(), cursor.at(1)) {
            (Some("show"), Some("layer")) => cursor.layer(false)?,
            (Some("camera"), _) => cursor.layer(true)?,
            (Some("show"), Some("screen")) | (Some("scene"), None | Some("onlayer")) => {
                return cursor.error("expected a displayable for an ATL block");
            }
            _ => cursor.display()?,
        };
        cursor.finish()?;
        Ok(header)
    }

    pub(super) fn media_statement(&self, line: &Line) -> Result<Option<StatementKind>, Diagnostic> {
        let mut cursor = Cursor {
            parser: self,
            tokens: &line.code,
            index: 0,
        };
        let first = cursor.peek().unwrap();
        let statement = match first {
            "image" => {
                cursor.index += 1;
                let name = cursor.image_name()?;
                cursor.require("=", "expected '=' or ':' after image name")?;
                let expression = cursor.rest_expression()?;
                MediaStatement::Image { name, expression }
            }
            "show" | "call" | "hide" if cursor.at(1) == Some("screen") => cursor.screen()?,
            "show" if cursor.at(1) == Some("layer") => cursor.layer(false)?,
            "camera" => cursor.layer(true)?,
            "scene" | "show" | "hide" => cursor.display()?,
            "play" | "queue" | "stop" => cursor.audio()?,
            "with" => {
                cursor.index += 1;
                let expression = cursor.simple_expression(false)?;
                MediaStatement::Simple {
                    keyword: "with".to_string(),
                    expression: Some(expression),
                }
            }
            "pause" => {
                cursor.index += 1;
                let expression = cursor.optional_expression()?;
                MediaStatement::Simple {
                    keyword: "pause".to_string(),
                    expression,
                }
            }
            "voice" => {
                cursor.index += 1;
                if cursor.take("sustain") {
                    MediaStatement::Simple {
                        keyword: "voice sustain".to_string(),
                        expression: None,
                    }
                } else {
                    MediaStatement::Simple {
                        keyword: "voice".to_string(),
                        expression: Some(cursor.simple_expression(false)?),
                    }
                }
            }
            "window" => {
                cursor.index += 1;
                let mut keyword = "window".to_string();
                if cursor.take("auto") {
                    keyword.push_str(" auto");
                    if matches!(cursor.peek(), Some("show" | "hide")) {
                        keyword.push(' ');
                        keyword.push_str(cursor.peek().unwrap());
                        cursor.index += 1;
                    }
                } else if matches!(cursor.peek(), Some("show" | "hide")) {
                    keyword.push(' ');
                    keyword.push_str(cursor.peek().unwrap());
                    cursor.index += 1;
                } else {
                    return cursor.error("expected window show, hide, or auto");
                }
                MediaStatement::Simple {
                    keyword,
                    expression: cursor.optional_expression()?,
                }
            }
            "nvl" => {
                cursor.index += 1;
                let Some(operation @ ("show" | "hide" | "clear")) = cursor.peek() else {
                    return cursor.error("expected nvl show, hide, or clear");
                };
                let keyword = format!("nvl {operation}");
                let clear = operation == "clear";
                cursor.index += 1;
                let expression = if clear {
                    None
                } else {
                    cursor.optional_expression()?
                };
                MediaStatement::Simple {
                    keyword,
                    expression,
                }
            }
            _ => return Ok(None),
        };
        cursor.finish()?;
        Ok(Some(StatementKind::Media(statement)))
    }
}

struct Cursor<'a, 'source> {
    parser: &'a Parser<'source>,
    tokens: &'a [Token],
    index: usize,
}

impl Cursor<'_, '_> {
    fn peek(&self) -> Option<&str> {
        self.at(self.index)
    }
    fn at(&self, index: usize) -> Option<&str> {
        self.tokens
            .get(index)
            .map(|token| &self.parser.source[token.span.clone()])
    }
    fn take(&mut self, keyword: &str) -> bool {
        if self.peek() == Some(keyword) {
            self.index += 1;
            true
        } else {
            false
        }
    }
    fn require(&mut self, keyword: &str, message: &str) -> Result<(), Diagnostic> {
        if self.take(keyword) {
            Ok(())
        } else {
            self.error(message)
        }
    }
    fn error<T>(&self, message: &str) -> Result<T, Diagnostic> {
        self.parser.error(
            self.tokens.get(self.index).map_or_else(
                || self.tokens.last().map_or(0, |token| token.span.end),
                |token| token.span.start,
            ),
            message,
        )
    }
    fn finish(&self) -> Result<(), Diagnostic> {
        if self.index == self.tokens.len() {
            Ok(())
        } else {
            self.error("unexpected text after built-in statement")
        }
    }
    fn name(&mut self) -> Result<Span, Diagnostic> {
        let Some(token) = self
            .tokens
            .get(self.index)
            .filter(|token| self.parser.name(token))
        else {
            return self.error("expected name");
        };
        self.index += 1;
        Ok(token.span.clone())
    }
    fn image_component(&mut self) -> Result<Option<Span>, Diagnostic> {
        let Some(first) = self.tokens.get(self.index) else {
            return Ok(None);
        };
        let text = &self.parser.source[first.span.clone()];
        if !image_chars(text) {
            return Ok(None);
        }
        let saved_index = self.index;
        let start = first.span.start;
        let mut end = first.span.end;
        self.index += 1;
        while let Some(next) = self.tokens.get(self.index) {
            if next.span.start != end || !image_chars(&self.parser.source[next.span.clone()]) {
                break;
            }
            end = next.span.end;
            self.index += 1;
        }
        if image_keyword(&self.parser.source[start..end]) {
            self.index = saved_index;
            return Ok(None);
        }
        Ok(Some(start..end))
    }
    fn image_name(&mut self) -> Result<Vec<Span>, Diagnostic> {
        let mut name = Vec::new();
        while let Some(component) = self.image_component()? {
            if self.parser.source[component.clone()].starts_with('-') {
                return self.parser.error(
                    component.start,
                    "image definition components may not start with '-'",
                );
            }
            name.push(component);
        }
        if name.is_empty() {
            return self.error("expected image name");
        }
        Ok(name)
    }
    fn optional_expression(&mut self) -> Result<Option<Span>, Diagnostic> {
        if self.index == self.tokens.len() {
            Ok(None)
        } else {
            self.simple_expression(false).map(Some)
        }
    }
    fn rest_expression(&mut self) -> Result<Span, Diagnostic> {
        let Some(first) = self.tokens.get(self.index) else {
            return self.error("expected Python expression");
        };
        let span = first.span.start..self.tokens.last().unwrap().span.end;
        self.parser.validate_expression(&span)?;
        self.index = self.tokens.len();
        Ok(span)
    }
    fn group(&mut self) -> Result<Span, Diagnostic> {
        let start_index = self.index;
        let open = match self.peek() {
            Some("(") => "(",
            Some("[") => "[",
            Some("{") => "{",
            _ => return self.error("expected parenthesized expression"),
        };
        let close = match open {
            "(" => ")",
            "[" => "]",
            _ => "}",
        };
        let mut depth = 0;
        loop {
            match self.peek() {
                Some(value) if value == open => depth += 1,
                Some(value) if value == close => {
                    depth -= 1;
                    if depth == 0 {
                        self.index += 1;
                        break;
                    }
                }
                None => return self.error("unclosed parenthesized expression"),
                _ => {}
            }
            self.index += 1;
        }
        Ok(self.tokens[start_index].span.start..self.tokens[self.index - 1].span.end)
    }
    // This is Ren'Py's simple-expression boundary grammar. Ruff validates the
    // resulting opaque Python slice; clause names never need Python rewriting.
    fn simple_expression(&mut self, image: bool) -> Result<Span, Diagnostic> {
        self.expression(image, true)
    }

    fn expression(&mut self, image: bool, operators: bool) -> Result<Span, Diagnostic> {
        let start_index = self.index;
        self.operators();
        self.atom(image)?;
        loop {
            if self.take(".") {
                self.name()?;
                continue;
            }
            if matches!(self.peek(), Some("(" | "[" | "{")) {
                self.group()?;
                continue;
            }
            if !operators {
                break;
            }
            let saved = self.index;
            self.operators();
            if self.index == saved {
                break;
            }
            self.atom(image)?;
        }
        let span = self.tokens[start_index].span.start..self.tokens[self.index - 1].span.end;
        self.parser.validate_expression(&span)?;
        Ok(span)
    }
    fn atom(&mut self, image: bool) -> Result<(), Diagnostic> {
        let Some(token) = self.tokens.get(self.index) else {
            return self.error("expected simple expression");
        };
        let text = &self.parser.source[token.span.clone()];
        if matches!(text, "(" | "[" | "{") {
            self.group()?;
            return Ok(());
        }
        if token.kind == TokenKind::String
            || (self.parser.name(token) && !(image && image_keyword(text)))
        {
            self.index += 1;
            return Ok(());
        }
        // Ren'Py's float() accepts decimal/scientific spelling only. Python
        // hexadecimal/complex literals must be parenthesized at this boundary.
        if text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
            || (text == "."
                && self.at(self.index + 1).is_some_and(|value| {
                    value.chars().next().is_some_and(|ch| ch.is_ascii_digit())
                }))
        {
            let bytes = self.parser.source.as_bytes();
            let mut end = token.span.start;
            while bytes.get(end).is_some_and(u8::is_ascii_digit) {
                end += 1;
            }
            if bytes.get(end) == Some(&b'.') {
                end += 1;
                while bytes.get(end).is_some_and(u8::is_ascii_digit) {
                    end += 1;
                }
            }
            if matches!(bytes.get(end), Some(b'e' | b'E')) {
                let mut exponent_end = end + 1;
                if matches!(bytes.get(exponent_end), Some(b'+' | b'-')) {
                    exponent_end += 1;
                }
                let exponent_start = exponent_end;
                while bytes.get(exponent_end).is_some_and(u8::is_ascii_digit) {
                    exponent_end += 1;
                }
                if exponent_end > exponent_start {
                    end = exponent_end;
                }
            }
            while self
                .tokens
                .get(self.index)
                .is_some_and(|token| token.span.end <= end)
            {
                self.index += 1;
            }
            if self.index == 0 || self.tokens[self.index - 1].span.end != end {
                return self.error("expected decimal simple expression");
            }
            return Ok(());
        }
        self.error("expected simple expression")
    }
    fn operators(&mut self) {
        while self.peek().is_some_and(|text| {
            matches!(
                text,
                "<" | ">"
                    | "="
                    | "!"
                    | "|"
                    | "^"
                    | "&"
                    | "+"
                    | "-"
                    | "*"
                    | "/"
                    | "%"
                    | "~"
                    | "@"
                    | "and"
                    | "or"
                    | "not"
                    | "in"
                    | "is"
            ) || (text == ":" && self.at(self.index + 1) == Some("="))
        }) {
            if self.peek() == Some(":") {
                self.index += 1;
            }
            self.index += 1;
        }
    }
    fn expression_list(&mut self, image: bool) -> Result<Vec<Span>, Diagnostic> {
        let mut values = vec![self.simple_expression(image)?];
        while self.take(",") {
            if self.index == self.tokens.len()
                || matches!(
                    self.peek(),
                    Some("with" | ":" | "onlayer" | "as" | "at" | "behind" | "zorder")
                )
            {
                break;
            }
            values.push(self.simple_expression(image)?);
        }
        Ok(values)
    }
    fn display(&mut self) -> Result<MediaStatement, Diagnostic> {
        let operation = self.peek().unwrap().to_string();
        self.index += 1;
        if operation == "scene" && self.index == self.tokens.len() {
            return Ok(MediaStatement::Display {
                operation,
                image: None,
                transition: None,
            });
        }
        if operation == "scene" && self.take("onlayer") {
            let Some(layer) = self.image_component()? else {
                return self.error("expected layer name");
            };
            return Ok(MediaStatement::Display {
                operation,
                image: Some(ImageSpecifier {
                    expression_keyword: None,
                    name: Vec::new(),
                    expression: None,
                    clauses: vec![Clause {
                        keyword: "onlayer".to_string(),
                        values: vec![layer],
                        comma_separated: false,
                    }],
                }),
                transition: None,
            });
        }
        let expression_keyword = if matches!(self.peek(), Some("expression" | "image")) {
            let word = self.peek().unwrap().to_string();
            self.index += 1;
            Some(word)
        } else {
            None
        };
        let mut name = Vec::new();
        let expression = if expression_keyword.is_some() {
            Some(self.simple_expression(true)?)
        } else {
            while let Some(component) = self.image_component()? {
                name.push(component);
            }
            if name.is_empty() {
                return self.error("expected image name or expression");
            }
            if self
                .peek()
                .is_some_and(|word| !image_keyword(word) && word != ":")
            {
                Some(self.simple_expression(true)?)
            } else {
                None
            }
        };
        let mut clauses = Vec::new();
        while let Some(keyword @ ("onlayer" | "at" | "as" | "zorder" | "behind")) = self.peek() {
            let keyword = keyword.to_string();
            if clauses
                .iter()
                .any(|clause: &Clause| clause.keyword == keyword)
            {
                return self.error("duplicate image clause");
            }
            self.index += 1;
            let values = match keyword.as_str() {
                "onlayer" => vec![self.image_component()?.ok_or_else(|| {
                    Diagnostic::at(
                        self.parser.source,
                        self.tokens[self.index - 1].span.end,
                        "expected layer name",
                    )
                })?],
                "as" => vec![self.name()?],
                "at" => self.expression_list(true)?,
                "zorder" => vec![self.simple_expression(true)?],
                "behind" => {
                    let mut names = vec![self.name()?];
                    while self.take(",") {
                        names.push(self.name()?);
                    }
                    names
                }
                _ => unreachable!(),
            };
            clauses.push(Clause {
                comma_separated: matches!(keyword.as_str(), "at" | "behind"),
                keyword,
                values,
            });
        }
        let transition = if self.take("with") {
            Some(self.simple_expression(false)?)
        } else {
            None
        };
        Ok(MediaStatement::Display {
            operation,
            image: Some(ImageSpecifier {
                expression_keyword,
                name,
                expression,
                clauses,
            }),
            transition,
        })
    }
    fn layer(&mut self, camera: bool) -> Result<MediaStatement, Diagnostic> {
        self.index += if camera { 1 } else { 2 };
        let layer = self.image_component()?;
        if !camera && layer.is_none() {
            return self.error("expected layer name");
        }
        let transforms = if self.take("at") {
            self.expression_list(false)?
        } else {
            Vec::new()
        };
        Ok(MediaStatement::Layer {
            camera,
            layer,
            transforms,
        })
    }
    fn audio(&mut self) -> Result<MediaStatement, Diagnostic> {
        let operation = self.peek().unwrap().to_string();
        self.index += 1;
        let channel = self.name()?;
        let file = if operation == "stop" {
            None
        } else {
            Some(self.simple_expression(false)?)
        };
        let mut clauses = Vec::new();
        while self.index < self.tokens.len() {
            let keyword = self.peek().unwrap().to_string();
            let flag = matches!(keyword.as_str(), "loop" | "noloop" | "if_changed");
            let valid = match operation.as_str() {
                "play" => matches!(
                    keyword.as_str(),
                    "fadeout" | "fadein" | "channel" | "loop" | "noloop" | "if_changed" | "volume"
                ),
                "queue" => matches!(
                    keyword.as_str(),
                    "fadein" | "channel" | "loop" | "noloop" | "volume"
                ),
                _ => matches!(keyword.as_str(), "fadeout" | "channel"),
            };
            if !valid {
                return self.error("unexpected audio clause");
            }
            self.index += 1;
            let values = if flag {
                Vec::new()
            } else {
                vec![self.simple_expression(false)?]
            };
            clauses.push(Clause {
                keyword,
                values,
                comma_separated: false,
            });
        }
        Ok(MediaStatement::Audio {
            operation,
            channel,
            file,
            clauses,
        })
    }
    fn screen(&mut self) -> Result<MediaStatement, Diagnostic> {
        let operation = self.peek().unwrap().to_string();
        self.index += 2;
        let expression = self.take("expression");
        // A screen expression may consume a call as part of its target. The
        // explicit `pass` separator preserves the reference's disambiguation.
        let name = if expression {
            self.simple_expression(false)?
        } else {
            self.name()?
        };
        let pass = expression && self.take("pass");
        let arguments = if operation != "hide" && self.peek() == Some("(") {
            let span = self.group()?;
            self.parser.validate_arguments(&span)?;
            Some(span)
        } else {
            None
        };
        let mut clauses = Vec::new();
        while let Some(keyword) = self.peek() {
            let valid = matches!(keyword, "with" | "onlayer")
                || (operation != "hide" && matches!(keyword, "nopredict" | "zorder" | "as"));
            if !valid {
                break;
            }
            let keyword = keyword.to_string();
            self.index += 1;
            let values = match keyword.as_str() {
                "nopredict" => Vec::new(),
                "onlayer" | "as" => vec![self.name()?],
                _ => vec![self.simple_expression(false)?],
            };
            clauses.push(Clause {
                keyword,
                values,
                comma_separated: false,
            });
        }
        Ok(MediaStatement::Screen {
            operation,
            expression,
            name,
            pass,
            arguments,
            clauses,
        })
    }
}

fn image_keyword(word: &str) -> bool {
    matches!(
        word,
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
    )
}
fn image_chars(word: &str) -> bool {
    !word.is_empty()
        && word.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || ch == '_'
                || ch == '-'
                || ('\u{a0}'..='\u{fffd}').contains(&ch)
        })
}
