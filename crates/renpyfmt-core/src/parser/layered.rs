//! Layered image grammar from Ren'Py's common/00layeredimage_ren.py.
use std::collections::HashSet;

use super::atl;
use super::media::{image_component_end, simple_expression_end};
use super::{Line, Parser};
use crate::Diagnostic;
use crate::syntax::layered::{ConditionBranch, LayerClause, LayeredStatement, PropertyValue, When};
use crate::syntax::{Span, StatementKind, Token};

impl Parser<'_> {
    pub(super) fn layered_statement(
        &mut self,
        line: &Line,
    ) -> Result<Option<StatementKind>, Diagnostic> {
        if self.text(&line.code[0]) != "layeredimage" {
            return Ok(None);
        }

        let mut cursor = LayerCursor::new(self, line, 1);
        let mut name = vec![cursor.component()?];
        while let Some(component) = cursor.optional_component()? {
            name.push(component);
        }
        cursor.require(":")?;
        cursor.finish()?;

        let mut state = Properties::default();
        let mut can_continue_condition = false;
        let body = self.nested_items(line, |parser, child| {
            let keyword = &parser.source[child.code[0].span.clone()];
            let kind = match keyword {
                "attribute" => parser.layer_entry(child, Scope::Attribute, false)?,
                "group" => parser.layer_entry(child, Scope::GroupHeader, false)?,
                "always" => parser.layer_entry(child, Scope::Always, false)?,
                "if" | "elif" | "else" => {
                    if keyword != "if" && !can_continue_condition {
                        return parser.error(
                            child.span.start,
                            "layered image branch requires a preceding if",
                        );
                    }
                    parser.layer_condition(child)?
                }
                "pass" => parser.layer_pass(child)?,
                _ => parser.layer_contents(child, Scope::Image, &mut state)?,
            };
            can_continue_condition = matches!(keyword, "if" | "elif");
            Ok(StatementKind::Layered(kind))
        })?;
        Ok(Some(StatementKind::Layered(LayeredStatement::Image {
            name,
            body,
        })))
    }

    fn layer_entry(
        &mut self,
        line: &Line,
        scope: Scope,
        group_has_variant: bool,
    ) -> Result<LayeredStatement, Diagnostic> {
        let mut cursor = LayerCursor::new(self, line, 1);
        let name = match scope {
            Scope::Attribute => Some(cursor.component()?),
            Scope::GroupHeader if !cursor.take("multiple") => Some(cursor.component()?),
            _ => None,
        };
        let mut state = Properties::default();
        let (clauses, atl) = cursor.clauses(scope, &mut state)?;
        let nested = !atl && cursor.take(":");
        cursor.finish()?;

        let body = if atl {
            Some(self.atl_body(line)?)
        } else if nested {
            let group_variant = state.static_variant;
            let scope = if scope == Scope::GroupHeader {
                Scope::GroupBody
            } else {
                scope
            };
            Some(self.nested_items(line, |parser, child| {
                let kind = match parser.text(&child.code[0]) {
                    "pass" => parser.layer_pass(child)?,
                    "attribute" if scope == Scope::GroupBody => {
                        parser.layer_entry(child, Scope::Attribute, group_variant)?
                    }
                    _ => parser.layer_contents(child, scope, &mut state)?,
                };
                Ok(StatementKind::Layered(kind))
            })?)
        } else {
            self.index += 1;
            None
        };

        match scope {
            Scope::Attribute => {
                if group_has_variant && state.static_variant {
                    return self.error(
                        line.span.start,
                        "an attribute and its group cannot both specify named variants",
                    );
                }
                if nested && state.displayable && state.static_variant {
                    return self.error(
                        line.span.start,
                        "an attribute with a displayable cannot specify a named variant",
                    );
                }
                Ok(LayeredStatement::Attribute {
                    name: name.unwrap(),
                    clauses,
                    body,
                })
            }
            Scope::GroupHeader => {
                if !state.static_variant && name.is_none() && state.names.contains("auto") {
                    return self.error(
                        line.span.start,
                        "an anonymous group cannot be both multiple and auto",
                    );
                }
                Ok(LayeredStatement::Group {
                    name,
                    clauses,
                    body,
                })
            }
            Scope::Always => {
                if nested && !state.displayable {
                    return self.error(
                        line.span.start,
                        "a layered image always block needs a displayable",
                    );
                }
                Ok(LayeredStatement::Always { clauses, body })
            }
            _ => unreachable!("only attribute, group, and always have inline entries"),
        }
    }

    fn layer_condition(&mut self, line: &Line) -> Result<LayeredStatement, Diagnostic> {
        let keyword = &self.source[line.code[0].span.clone()];
        let code = &line.code[1..];
        if code.last().is_none_or(|token| self.text(token) != ":") {
            return self.error(line.span.end, "expected ':' after layered image branch");
        }
        let condition = &code[..code.len() - 1];
        let branch = match keyword {
            "if" | "elif" => {
                if condition.is_empty() {
                    return self.error(line.span.end, "expected a layered image branch condition");
                }
                let span = self.code_span(condition)?;
                self.validate_expression(&span)?;
                if keyword == "if" {
                    ConditionBranch::If(span)
                } else {
                    ConditionBranch::Elif(span)
                }
            }
            "else" if condition.is_empty() => ConditionBranch::Else,
            _ => return self.error(line.span.start, "unexpected text after layered image else"),
        };
        let mut state = Properties::default();
        let mut nested_branch_open = false;
        let body = self.nested_items(line, |parser, child| {
            let keyword = &parser.source[child.code[0].span.clone()];
            let kind = match keyword {
                "if" if !state.displayable => {
                    state.displayable = true;
                    parser.layer_condition(child)?
                }
                "if" => return parser.error(
                    child.span.start,
                    "a layered image branch can have only one displayable or nested conditional",
                ),
                "elif" | "else" if nested_branch_open => parser.layer_condition(child)?,
                "elif" | "else" => {
                    return parser.error(
                        child.span.start,
                        "layered image branch requires a preceding if",
                    );
                }
                _ => parser.layer_contents(child, Scope::Condition, &mut state)?,
            };
            nested_branch_open = matches!(keyword, "if" | "elif");
            Ok(StatementKind::Layered(kind))
        })?;
        if !state.displayable {
            return self.error(
                line.span.start,
                "a layered image branch needs a displayable or a nested conditional",
            );
        }
        Ok(LayeredStatement::Condition { branch, body })
    }

    fn layer_contents(
        &mut self,
        line: &Line,
        scope: Scope,
        state: &mut Properties,
    ) -> Result<LayeredStatement, Diagnostic> {
        let mut cursor = LayerCursor::new(self, line, 0);
        let (clauses, atl) = cursor.clauses(scope, state)?;
        if clauses.is_empty() {
            return self.error(
                line.span.start,
                "expected a layered image property or layer",
            );
        }
        cursor.finish()?;

        let atl = if atl {
            Some(self.atl_body(line)?)
        } else {
            self.index += 1;
            None
        };
        Ok(LayeredStatement::Contents { clauses, atl })
    }

    fn layer_pass(&mut self, line: &Line) -> Result<LayeredStatement, Diagnostic> {
        LayerCursor::new(self, line, 1).finish()?;
        self.index += 1;
        Ok(LayeredStatement::Pass)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Image,
    Attribute,
    GroupHeader,
    GroupBody,
    Always,
    Condition,
}

impl Scope {
    fn accepts_property(self, property: &str) -> bool {
        if atl::is_property(property) || property == "at" {
            return true;
        }
        if self == Self::Image {
            // Fixed accepts the position and box properties from sl2/slproperties.py.
            return matches!(
                property,
                "anchor"
                    | "xanchor"
                    | "yanchor"
                    | "pos"
                    | "xpos"
                    | "ypos"
                    | "align"
                    | "xalign"
                    | "yalign"
                    | "offset"
                    | "xoffset"
                    | "yoffset"
                    | "maximum"
                    | "xmaximum"
                    | "ymaximum"
                    | "minimum"
                    | "xminimum"
                    | "yminimum"
                    | "area"
                    | "clipping"
                    | "xfill"
                    | "yfill"
                    | "xcenter"
                    | "ycenter"
                    | "xycenter"
                    | "xsize"
                    | "ysize"
                    | "xysize"
                    | "alt"
                    | "debug"
                    | "box_align"
                    | "box_justify"
                    | "box_layout"
                    | "box_wrap"
                    | "box_wrap_spacing"
                    | "box_reverse"
                    | "justify"
                    | "order_reverse"
                    | "spacing"
                    | "first_spacing"
                    | "fit_first"
                    | "xfit"
                    | "yfit"
                    | "image_format"
                    | "format_function"
                    | "attribute_function"
                    | "offer_screen"
            );
        }
        matches!(property, "when" | "if_all" | "if_any" | "if_not")
            || matches!(
                (self, property),
                (Self::Attribute, "variant" | "default")
                    | (Self::GroupHeader | Self::GroupBody, "auto")
                    | (Self::GroupHeader, "prefix" | "variant" | "multiple")
            )
    }

    fn accepts_displayable(self) -> bool {
        matches!(self, Self::Attribute | Self::Always | Self::Condition)
    }
}

#[derive(Default)]
struct Properties {
    names: HashSet<String>,
    atl: bool,
    displayable: bool,
    static_variant: bool,
}

struct LayerCursor<'a, 'source> {
    parser: &'a Parser<'source>,
    code: &'a [Token],
    end: usize,
    index: usize,
}

impl<'a, 'source> LayerCursor<'a, 'source> {
    fn new(parser: &'a Parser<'source>, line: &'a Line, index: usize) -> Self {
        Self {
            parser,
            code: &line.code,
            end: line.span.end,
            index,
        }
    }

    fn clauses(
        &mut self,
        scope: Scope,
        state: &mut Properties,
    ) -> Result<(Vec<LayerClause>, bool), Diagnostic> {
        let mut clauses = Vec::new();
        while let Some(token) = self.code.get(self.index) {
            let name = token.span.clone();
            let keyword = &self.parser.source[name.clone()];
            let clause = if scope.accepts_property(keyword) {
                self.index += 1;
                let value = match keyword {
                    "auto" | "default" | "multiple" => PropertyValue::Flag,
                    "when" => PropertyValue::When(self.when_or()?),
                    "variant" | "prefix" => match self.optional_component()? {
                        Some(span) => PropertyValue::Component(span),
                        None => PropertyValue::Expression(self.expression(false)?),
                    },
                    "at" if self.take("transform") => {
                        self.require(":")?;
                        PropertyValue::Atl
                    }
                    _ => PropertyValue::Expression(self.expression(keyword == "at")?),
                };
                let is_atl = matches!(value, PropertyValue::Atl);
                let duplicate = if is_atl {
                    std::mem::replace(&mut state.atl, true)
                } else {
                    !state.names.insert(keyword.to_owned())
                };
                if duplicate {
                    return self.parser.error(
                        name.start,
                        format!("duplicate layered image property '{keyword}'"),
                    );
                }
                if keyword == "variant" && matches!(value, PropertyValue::Component(_)) {
                    state.static_variant = true;
                }
                let clause = LayerClause::Property { name, value };
                if is_atl {
                    clauses.push(clause);
                    return Ok((clauses, true));
                }
                clause
            } else if keyword != ":" && scope.accepts_displayable() {
                if state.displayable {
                    return self.parser.error(
                        name.start,
                        "a layered image layer can have only one displayable",
                    );
                }
                state.displayable = true;
                if self.take("image") {
                    self.require(":")?;
                    clauses.push(LayerClause::ImageAtl);
                    return Ok((clauses, true));
                }
                if scope == Scope::Attribute && self.take("null") {
                    LayerClause::Null(name)
                } else {
                    LayerClause::Displayable(self.expression(false)?)
                }
            } else {
                break;
            };
            clauses.push(clause);
        }
        Ok((clauses, false))
    }

    fn expression(&mut self, comma: bool) -> Result<Span, Diagnostic> {
        let start = self.index;
        loop {
            self.index = simple_expression_end(self.parser, self.code, self.index, true)?;
            if !comma || !self.take(",") || matches!(self.peek(), None | Some(":")) {
                break;
            }
        }
        self.parser.code_span(&self.code[start..self.index])
    }

    fn when_or(&mut self) -> Result<When, Diagnostic> {
        let mut left = self.when_and()?;
        while self.take("or") {
            left = When::Or(Box::new(left), Box::new(self.when_and()?));
        }
        Ok(left)
    }

    fn when_and(&mut self) -> Result<When, Diagnostic> {
        let mut left = self.when_atom()?;
        while self.take("and") {
            left = When::And(Box::new(left), Box::new(self.when_atom()?));
        }
        Ok(left)
    }

    fn when_atom(&mut self) -> Result<When, Diagnostic> {
        if self.take("not") {
            return Ok(When::Not(Box::new(self.when_atom()?)));
        }
        if self.take("(") {
            let expression = self.when_or()?;
            self.require(")")?;
            return Ok(When::Group(Box::new(expression)));
        }
        self.component().map(When::Attribute)
    }

    fn optional_component(&mut self) -> Result<Option<Span>, Diagnostic> {
        let start = self.index;
        let Some(end) = image_component_end(self.parser, self.code, start)? else {
            return Ok(None);
        };
        self.index = end;
        self.parser.code_span(&self.code[start..end]).map(Some)
    }

    fn component(&mut self) -> Result<Span, Diagnostic> {
        self.optional_component()?.ok_or_else(|| {
            Diagnostic::at(
                self.parser.source,
                self.position(),
                "expected an image name component",
            )
        })
    }

    fn peek(&self) -> Option<&str> {
        self.code
            .get(self.index)
            .map(|token| self.parser.text(token))
    }

    fn take(&mut self, text: &str) -> bool {
        if self.peek() == Some(text) {
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn require(&mut self, text: &str) -> Result<(), Diagnostic> {
        if self.take(text) {
            Ok(())
        } else {
            self.parser.error(
                self.position(),
                format!("expected '{text}' in layered image"),
            )
        }
    }

    fn finish(&self) -> Result<(), Diagnostic> {
        if self.index == self.code.len() {
            Ok(())
        } else {
            self.parser
                .error(self.position(), "unexpected text in layered image")
        }
    }

    fn position(&self) -> usize {
        self.code
            .get(self.index)
            .map_or(self.end, |token| token.span.start)
    }
}
