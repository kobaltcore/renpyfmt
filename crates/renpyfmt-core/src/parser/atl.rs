//! Source grammar for the built-in ATL parser in Ren'Py's atl.py.
use super::media::simple_expression_end;
use super::{Line, Parser};
use crate::Diagnostic;
use crate::syntax::atl::{AtlClause, AtlCommand, AtlStatement, Warper};
use crate::syntax::{Item, Span, StatementKind, Token};

// The static entries in renpy.display.transform, including aliases and GL properties.
pub(super) fn is_property(name: &str) -> bool {
    include_str!("atl_properties.txt")
        .lines()
        .any(|property| property == name)
}

fn is_interpolation_property(name: &str) -> bool {
    is_property(name)
        || ["u_", "gl_texture_wrap_", "gl_texture_scaling_"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

// Decorated warpers from atl.py and common/000atl.rpy.
const WARPERS: &[&str] = &[
    "pause",
    "instant",
    "linear",
    "ease",
    "easein",
    "easeout",
    "ease_quad",
    "easein_quad",
    "easeout_quad",
    "ease_cubic",
    "easein_cubic",
    "easeout_cubic",
    "ease_quart",
    "easein_quart",
    "easeout_quart",
    "ease_quint",
    "easein_quint",
    "easeout_quint",
    "ease_expo",
    "easein_expo",
    "easeout_expo",
    "ease_circ",
    "easein_circ",
    "easeout_circ",
    "ease_back",
    "easein_back",
    "easeout_back",
    "ease_elastic",
    "easein_elastic",
    "easeout_elastic",
    "ease_bounce",
    "easein_bounce",
    "easeout_bounce",
];

impl Parser<'_> {
    pub(super) fn atl_statement(
        &mut self,
        line: &Line,
    ) -> Result<Option<StatementKind>, Diagnostic> {
        let first = self.text(&line.code[0]);
        let has_colon = self.text(line.code.last().unwrap()) == ":";
        let header = &line.code[..line.code.len() - usize::from(has_colon)];
        let statement = match first {
            "transform" => {
                if !has_colon {
                    return self.error(line.span.end, "expected ':' after transform header");
                }
                let (priority, index) = self.integer(header, 1)?;
                let mut cursor = Cursor::new(self, header, index);
                let first = cursor.word(false)?;
                let mut name = first;
                while cursor.take(".") {
                    name.end = cursor.word(true)?.end;
                }
                let parameters = if cursor.peek() == Some("(") {
                    let end = self.group_end(header, cursor.index)?;
                    let span = self.code_span(&header[cursor.index..end])?;
                    self.validate_transform_parameters(&span)?;
                    cursor.index = end;
                    Some(span)
                } else {
                    None
                };
                cursor.finish()?;
                AtlStatement::Transform {
                    priority,
                    name,
                    parameters,
                    body: self.atl_body(line)?,
                }
            }
            "image" if has_colon => AtlStatement::Image {
                name: self.atl_image_name(header)?,
                body: self.atl_body(line)?,
            },
            "show" | "scene" | "camera" if has_colon => AtlStatement::Display {
                header: self.atl_display_header(header)?,
                body: self.atl_body(line)?,
            },
            _ => return Ok(None),
        };
        Ok(Some(StatementKind::Atl(statement)))
    }

    fn validate_transform_parameters(&self, span: &Span) -> Result<(), Diagnostic> {
        self.validate_parameters(span)?;
        let mut keyword_only = false;
        for part in self.signature_parts(span)? {
            if self.text(&part[0]) == "*" {
                if part.len() > 1 {
                    return self.error(
                        part[0].span.start,
                        "transform does not take variadic parameters",
                    );
                }
                keyword_only = true;
            } else if keyword_only && part.len() == 1 {
                return self.error(
                    part[0].span.start,
                    "transform keyword-only parameter requires a default",
                );
            }
        }
        Ok(())
    }

    pub(super) fn atl_body(&mut self, line: &Line) -> Result<Vec<Item>, Diagnostic> {
        self.nested_items(line, Self::atl_command_line)
    }

    fn atl_command_line(&mut self, line: &Line) -> Result<StatementKind, Diagnostic> {
        let mut cursor = Cursor::new(self, &line.code, 0);
        let mut commands = Vec::new();
        let mut body_kind = None;
        while cursor.peek().is_some() {
            let (command, child) = cursor.command()?;
            if child.is_some()
                && commands
                    .iter()
                    .any(|command| !matches!(command, AtlCommand::Repeat(_)))
            {
                return cursor.error("only repeat can precede a block on the same ATL line");
            }
            commands.push(command);
            if child.is_some() {
                cursor.require(":")?;
                body_kind = child;
                break;
            }
            if cursor.peek().is_some() {
                cursor.require(",")?;
            }
        }
        cursor.finish()?;
        let body = match body_kind {
            Some(Body::Commands) => Some(self.atl_body(line)?),
            Some(Body::Interpolation {
                mut previous_expression,
            }) => Some(self.nested_items(line, |parser, property_line| {
                let mut cursor = Cursor::new(parser, &property_line.code, 0);
                let clauses = cursor.clauses(&mut previous_expression, false)?;
                cursor.finish()?;
                parser.index += 1;
                Ok(StatementKind::Atl(AtlStatement::InterpolationLine(clauses)))
            })?),
            None => {
                self.index += 1;
                None
            }
        };
        Ok(StatementKind::Atl(AtlStatement::Commands {
            commands,
            body,
        }))
    }
}

#[derive(Clone, Copy)]
enum Body {
    Commands,
    Interpolation { previous_expression: bool },
}

struct Cursor<'a, 'source> {
    parser: &'a Parser<'source>,
    tokens: &'a [Token],
    index: usize,
}

impl<'a, 'source> Cursor<'a, 'source> {
    fn new(parser: &'a Parser<'source>, tokens: &'a [Token], index: usize) -> Self {
        Self {
            parser,
            tokens,
            index,
        }
    }

    fn peek(&self) -> Option<&str> {
        self.tokens
            .get(self.index)
            .map(|token| self.parser.text(token))
    }

    fn take(&mut self, value: &str) -> bool {
        if self.peek() == Some(value) {
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn require(&mut self, value: &str) -> Result<(), Diagnostic> {
        if self.take(value) {
            Ok(())
        } else {
            self.error(format!("expected '{value}' in ATL statement"))
        }
    }

    fn error<T>(&self, message: impl Into<String>) -> Result<T, Diagnostic> {
        let offset = self.tokens.get(self.index).map_or_else(
            || self.tokens.last().unwrap().span.end,
            |token| token.span.start,
        );
        self.parser.error(offset, message)
    }

    fn finish(&self) -> Result<(), Diagnostic> {
        if self.peek().is_some() {
            self.error("unexpected text after ATL statement")
        } else {
            Ok(())
        }
    }

    fn word(&mut self, allow_keyword: bool) -> Result<Span, Diagnostic> {
        let Some(token) = self.tokens.get(self.index).filter(|token| {
            if allow_keyword {
                self.parser.word(token)
            } else {
                self.parser.name(token)
            }
        }) else {
            return self.error("expected ATL name");
        };
        self.index += 1;
        Ok(token.span.clone())
    }

    fn expression(&mut self) -> Result<Span, Diagnostic> {
        let start = self.index;
        self.index = simple_expression_end(self.parser, self.tokens, start, true)?;
        self.parser.code_span(&self.tokens[start..self.index])
    }

    fn optional_expression(&mut self) -> Result<Option<Span>, Diagnostic> {
        if matches!(self.peek(), None | Some(":" | ",")) {
            Ok(None)
        } else {
            self.expression().map(Some)
        }
    }

    fn command(&mut self) -> Result<(AtlCommand, Option<Body>), Diagnostic> {
        let mut body = None;
        let command = match self.peek().unwrap() {
            "repeat" => {
                self.index += 1;
                AtlCommand::Repeat(self.optional_expression()?)
            }
            "block" => {
                self.index += 1;
                body = Some(Body::Commands);
                AtlCommand::Block
            }
            "contains" => {
                self.index += 1;
                let value = self.optional_expression()?;
                if value.is_none() {
                    body = Some(Body::Commands);
                }
                AtlCommand::Contains(value)
            }
            "parallel" => {
                self.index += 1;
                body = Some(Body::Commands);
                AtlCommand::Parallel
            }
            "choice" => {
                self.index += 1;
                body = Some(Body::Commands);
                AtlCommand::Choice(self.optional_expression()?)
            }
            "on" => {
                self.index += 1;
                let mut names = vec![self.word(true)?];
                while self.take(",") && self.peek() != Some(":") {
                    names.push(self.word(true)?);
                }
                body = Some(Body::Commands);
                AtlCommand::On(names)
            }
            "time" => {
                self.index += 1;
                AtlCommand::Time(self.expression()?)
            }
            "function" => {
                self.index += 1;
                AtlCommand::Function(self.expression()?)
            }
            "event" => {
                self.index += 1;
                AtlCommand::Event(self.word(true)?)
            }
            "pass" => {
                self.index += 1;
                AtlCommand::Pass
            }
            "animation" => {
                self.index += 1;
                AtlCommand::Animation
            }
            _ => {
                let warper = if self.take("warp") {
                    Some(Warper::Function {
                        function: self.expression()?,
                        duration: self.expression()?,
                    })
                } else if self.peek().is_some_and(|word| WARPERS.contains(&word)) {
                    Some(Warper::Named {
                        name: self.word(false)?,
                        duration: self.expression()?,
                    })
                } else {
                    None
                };
                let mut previous_expression = false;
                let clauses = self.clauses(&mut previous_expression, true)?;
                if warper.is_some() && self.peek() == Some(":") {
                    body = Some(Body::Interpolation {
                        previous_expression,
                    });
                } else if warper.is_none() && clauses.is_empty() {
                    return self.error("expected ATL statement");
                }
                AtlCommand::Interpolate { warper, clauses }
            }
        };
        Ok((command, body))
    }

    fn clauses(
        &mut self,
        previous_expression: &mut bool,
        inline: bool,
    ) -> Result<Vec<AtlClause>, Diagnostic> {
        let mut clauses = Vec::new();
        while let Some(word) = self.peek().filter(|word| !matches!(*word, ":" | ",")) {
            let clause = match word {
                "pass" => {
                    self.index += 1;
                    AtlClause::Pass
                }
                "clockwise" | "counterclockwise" => {
                    let clockwise = word == "clockwise";
                    self.index += 1;
                    AtlClause::Revolution { clockwise }
                }
                "circles" if inline => {
                    self.index += 1;
                    AtlClause::Circles(self.expression()?)
                }
                "circles" => {
                    return self
                        .error("circles requires an expression on the interpolation header");
                }
                property if is_interpolation_property(property) => {
                    let orientation = property == "orientation";
                    let name = self.word(false)?;
                    let value = self.expression()?;
                    let mut knots = Vec::new();
                    while self.take("knot") {
                        knots.push(self.expression()?);
                    }
                    if orientation && !knots.is_empty() {
                        return self
                            .parser
                            .error(name.start, "orientation does not support spline knots");
                    }
                    AtlClause::Property { name, value, knots }
                }
                _ => {
                    if *previous_expression {
                        return self.error("consecutive ATL expressions must be separated by pass");
                    }
                    let value = self.expression()?;
                    let transition = if self.take("with") {
                        Some(self.expression()?)
                    } else {
                        None
                    };
                    AtlClause::Expression { value, transition }
                }
            };
            *previous_expression = matches!(clause, AtlClause::Expression { .. });
            clauses.push(clause);
        }
        Ok(clauses)
    }
}
