//! Built-in Screen Language 2 grammar from Ren'Py's sl2/slparser.py.
#[path = "screen_properties.rs"]
mod properties;

use std::collections::HashSet;

use super::media::simple_expression_end;
use super::{Line, Parser};
use crate::Diagnostic;
use crate::lexer::decimal_value;
use crate::syntax::screen::{ScreenBranch, ScreenDisplayable, ScreenProperty, ScreenStatement};
use crate::syntax::{Item, Span, StatementKind, Token, TokenKind};
use properties::{Children, Displayable, contains, displayable};

#[derive(Clone, Copy)]
enum Site {
    Definition,
    Displayable(Displayable),
    Use,
    UseQualifiers,
    For,
    ShowIf,
}

impl Site {
    fn accepts_children(self) -> bool {
        !matches!(self, Self::Displayable(spec) if spec.children == Children::None)
    }

    fn accepts_has(self) -> bool {
        matches!(self, Self::Use)
            || matches!(self, Self::Displayable(spec) if spec.children == Children::One)
    }

    fn accepts_property(self, name: &str) -> bool {
        match self {
            Self::Definition => contains(
                "modal zorder variant predict style_group style_prefix layer sensitive roll_forward",
                name,
            ),
            Self::Displayable(spec) => spec.accepts(name),
            Self::Use => contains("style_group style_prefix", name),
            Self::UseQualifiers => name == "id",
            Self::For | Self::ShowIf => false,
        }
    }
}

struct Contents<'a> {
    site: Site,
    properties: HashSet<&'a str>,
    allows_has: bool,
    allows_docstring_and_tag: bool,
    has_atl: bool,
    has_child: bool,
    has_arguments: bool,
    previous_branch: Option<Site>,
    missing_positionals: Option<(usize, usize, usize)>,
}

impl<'a> Contents<'a> {
    fn new(site: Site) -> Self {
        Self {
            site,
            properties: HashSet::new(),
            allows_has: site.accepts_has(),
            allows_docstring_and_tag: matches!(site, Site::Definition),
            has_atl: false,
            has_child: false,
            has_arguments: false,
            previous_branch: None,
            missing_positionals: None,
        }
    }

    fn conditional(site: Site) -> Self {
        let mut contents = Self::new(site);
        contents.allows_has = false;
        contents.allows_docstring_and_tag = false;
        contents
    }

    fn check_positionals(&self, parser: &Parser<'_>) -> Result<(), Diagnostic> {
        if let Some((offset, expected, actual)) = self.missing_positionals
            && !self.has_arguments
        {
            return parser.error(
                offset,
                format!("displayable expects {expected} positional arguments, got {actual}"),
            );
        }
        Ok(())
    }
}

impl<'a> Parser<'a> {
    pub(super) fn screen_statement(
        &mut self,
        line: &Line,
    ) -> Result<Option<StatementKind>, Diagnostic> {
        if self.text(&line.code[0]) != "screen" {
            return Ok(None);
        }
        let code = &line.code;
        let (version, mut index) = self.integer(code, 1)?;
        if let Some(span) = &version {
            let version: String = self.source[span.clone()]
                .chars()
                .map(|ch| {
                    decimal_value(ch)
                        .and_then(|digit| char::from_digit(digit, 10))
                        .unwrap_or(ch)
                })
                .collect();
            if !matches!(version.parse::<i32>(), Ok(0..=2)) {
                return self.error(
                    span.start,
                    "screen language version must be between 0 and 2",
                );
            }
        }
        let name = self.screen_word(line, &mut index, "expected screen name")?;
        let parameters = if self.screen_at(code, index) == Some("(") {
            let start = index;
            index = self.group_end(code, index)?;
            let span = self.code_span(&code[start..index])?;
            self.validate_parameters(&span)?;
            Some(span)
        } else {
            None
        };
        let mut contents = Contents::new(Site::Definition);
        let (properties, ending) = self.screen_properties(line, index, true, &mut contents)?;
        if ending != Ending::Block {
            return self.error(line.span.end, "expected ':' after screen definition");
        }
        let body = self.screen_block(line, &mut contents)?;
        Ok(Some(StatementKind::Screen(ScreenStatement::Definition {
            version,
            name,
            parameters,
            properties,
            body,
        })))
    }

    fn screen_block(
        &mut self,
        line: &Line,
        contents: &mut Contents<'a>,
    ) -> Result<Vec<Item>, Diagnostic> {
        self.nested_items(line, |parser, child| parser.screen_child(child, contents))
    }

    fn screen_child(
        &mut self,
        line: &Line,
        contents: &mut Contents<'a>,
    ) -> Result<StatementKind, Diagnostic> {
        let first = &line.code[0];
        let word = &self.source[first.span.clone()];
        let previous_branch = contents.previous_branch.take();
        let kind = match word {
            "if" | "showif" | "elif" | "else" => {
                self.screen_conditional(line, contents, previous_branch)?
            }
            "pass" | "break" | "continue" | "transclude"
                if word == "pass"
                    || (word == "transclude" && contents.site.accepts_children())
                    || (matches!(contents.site, Site::For) && word != "transclude") =>
            {
                self.screen_end(line, 1)?;
                self.index += 1;
                contents.has_child |= word != "pass";
                match word {
                    "pass" => ScreenStatement::Pass,
                    "break" => ScreenStatement::Break,
                    "continue" => ScreenStatement::Continue,
                    _ => ScreenStatement::Transclude,
                }
            }
            "$" | "python" if contents.site.accepts_children() => {
                if word == "python" {
                    self.screen_colon(line, 1)?;
                    self.screen_end(line, 2)?;
                }
                contents.has_child = true;
                return Ok(self.init_statement(line)?.expect("screen Python statement"));
            }
            "default" if contents.site.accepts_children() => {
                let mut index = 1;
                let name = self.screen_word(line, &mut index, "expected screen variable name")?;
                if self.screen_at(&line.code, index) != Some("=") {
                    return self.error(
                        self.screen_offset(line, index),
                        "expected '=' after screen default name",
                    );
                }
                let value = self.screen_expression(line, index + 1, line.code.len())?;
                self.index += 1;
                contents.has_child = true;
                ScreenStatement::Default { name, value }
            }
            "for" if contents.site.accepts_children() => {
                contents.has_child = true;
                self.screen_for(line)?
            }
            "use" if contents.site.accepts_children() => {
                contents.has_child = true;
                self.screen_use(line)?
            }
            "has" => {
                if !contents.allows_has || contents.has_child {
                    return self.error(
                        first.span.start,
                        "'has' requires a single-child container before its children",
                    );
                }
                contents.check_positionals(self)?;
                let Some(spec) = self
                    .screen_at(&line.code, 1)
                    .and_then(displayable)
                    .filter(|spec| spec.layout)
                else {
                    return self.error(
                        self.screen_offset(line, 1),
                        "expected a displayable layout after 'has'",
                    );
                };
                let (node, layout) = self.screen_displayable(line, 1, spec, true)?;
                // The rest of the physical block belongs to the layout while
                // retaining its source indentation relative to the `has` line.
                *contents = layout;
                ScreenStatement::Has(node)
            }
            _ if first.kind == TokenKind::String && contents.allows_docstring_and_tag => {
                self.screen_end(line, 1)?;
                self.validate_expression(&first.span)?;
                self.index += 1;
                ScreenStatement::Docstring(first.span.clone())
            }
            _ => {
                if let Some(spec) = displayable(word).filter(|_| contents.site.accepts_children()) {
                    contents.has_child = true;
                    let (displayable, _) = self.screen_displayable(line, 0, spec, false)?;
                    ScreenStatement::Displayable(displayable)
                } else {
                    let (properties, ending) = self.screen_properties(line, 0, false, contents)?;
                    match ending {
                        Ending::Line => {
                            self.index += 1;
                            ScreenStatement::Properties(properties)
                        }
                        Ending::Atl => ScreenStatement::Transform {
                            properties,
                            body: self.atl_body(line)?,
                        },
                        Ending::Block => unreachable!("property line without a displayable"),
                    }
                }
            }
        };
        Ok(StatementKind::Screen(kind))
    }

    fn screen_displayable(
        &mut self,
        line: &Line,
        start: usize,
        spec: Displayable,
        layout: bool,
    ) -> Result<(ScreenDisplayable, Contents<'a>), Diagnostic> {
        let mut index = start + 1;
        let mut arguments = Vec::new();
        for _ in 0..spec.positionals {
            if index == line.code.len() || self.screen_at(&line.code, index) == Some(":") {
                break;
            }
            let start = index;
            index = simple_expression_end(self, &line.code, index, true)?;
            arguments.push(self.code_span(&line.code[start..index])?);
        }
        let name = line.code[start].span.clone();
        let mut contents = Contents::new(Site::Displayable(spec));
        if arguments.len() < spec.positionals {
            contents.missing_positionals = Some((name.start, spec.positionals, arguments.len()));
        }
        let (properties, ending) = self.screen_properties(line, index, true, &mut contents)?;
        let body = match ending {
            Ending::Block => Some(self.screen_block(line, &mut contents)?),
            Ending::Atl => Some(self.atl_body(line)?),
            Ending::Line => {
                self.index += 1;
                None
            }
        };
        if !layout {
            contents.check_positionals(self)?;
        }
        Ok((
            ScreenDisplayable {
                name,
                arguments,
                properties,
                body,
            },
            contents,
        ))
    }

    fn screen_conditional(
        &mut self,
        line: &Line,
        contents: &mut Contents<'a>,
        previous: Option<Site>,
    ) -> Result<ScreenStatement, Diagnostic> {
        let keyword = self.text(&line.code[0]);
        let (branch, site) = match keyword {
            "if" => (ScreenBranch::If, contents.site),
            "showif" if contents.site.accepts_children() => (ScreenBranch::ShowIf, Site::ShowIf),
            "elif" | "else" => {
                let Some(site) = previous else {
                    return self.error(
                        line.span.start,
                        "expected preceding screen conditional branch",
                    );
                };
                (
                    if keyword == "elif" {
                        ScreenBranch::Elif
                    } else {
                        ScreenBranch::Else
                    },
                    site,
                )
            }
            _ => {
                return self.error(
                    line.span.start,
                    "'showif' is not a valid child of this displayable",
                );
            }
        };
        let colon = self.screen_condition_colon(line, 1)?;
        let condition = if branch == ScreenBranch::Else {
            if colon != 1 {
                return self.error(line.code[1].span.start, "unexpected condition after 'else'");
            }
            None
        } else {
            Some(self.screen_expression(line, 1, colon)?)
        };
        let mut child_contents = Contents::conditional(site);
        let body = self.screen_block(line, &mut child_contents)?;
        contents.previous_branch = (branch != ScreenBranch::Else).then_some(site);
        contents.has_child |= child_contents.has_child || matches!(site, Site::ShowIf);
        if !matches!(site, Site::ShowIf) {
            contents.has_arguments |= child_contents.has_arguments;
        }
        Ok(ScreenStatement::Conditional {
            branch,
            condition,
            body,
        })
    }

    fn screen_for(&mut self, line: &Line) -> Result<ScreenStatement, Diagnostic> {
        let code = &line.code;
        let mut index = 1;
        self.screen_pattern(line, &mut index)?;
        let pattern = self.code_span(&code[1..index])?;
        let mut index_expression = None;
        if self.screen_at(code, index) == Some("index") {
            index += 1;
            let end = simple_expression_end(self, code, index, false)?;
            index_expression = Some(self.code_span(&code[index..end])?);
            index = end;
        }
        if self.screen_at(code, index) != Some("in") {
            return self.error(
                self.screen_offset(line, index),
                "expected 'in' in screen for statement",
            );
        }
        let colon = self.screen_condition_colon(line, index + 1)?;
        let iterable = self.screen_expression(line, index + 1, colon)?;
        let body = self.screen_block(line, &mut Contents::new(Site::For))?;
        Ok(ScreenStatement::For {
            pattern,
            index: index_expression,
            iterable,
            body,
        })
    }

    fn screen_pattern(&self, line: &Line, index: &mut usize) -> Result<(), Diagnostic> {
        let code = &line.code;
        let start = *index;
        loop {
            if self.screen_at(code, *index) == Some("(") {
                *index += 1;
                self.screen_pattern(line, index)?;
                if self.screen_at(code, *index) != Some(")") {
                    return self.error(
                        self.screen_offset(line, *index),
                        "expected ')' in tuple pattern",
                    );
                }
                *index += 1;
            } else if code.get(*index).is_some_and(|token| self.name(token)) {
                *index += 1;
            } else if *index != start && matches!(self.screen_at(code, *index), Some(")" | "in")) {
                // Ren'Py accepts a trailing comma in an assignment pattern.
                return Ok(());
            } else {
                return self.error(
                    self.screen_offset(line, *index),
                    "expected variable or tuple pattern",
                );
            }
            if self.screen_at(code, *index) != Some(",") {
                return Ok(());
            }
            *index += 1;
        }
    }

    fn screen_use(&mut self, line: &Line) -> Result<ScreenStatement, Diagnostic> {
        let code = &line.code;
        let expression = self.screen_at(code, 1) == Some("expression");
        let mut index = 1;
        let target = if expression {
            index = simple_expression_end(self, code, 2, true)?;
            self.code_span(&code[2..index])?
        } else {
            self.screen_word(line, &mut index, "expected screen name after 'use'")?
        };
        let pass = expression && self.screen_at(code, index) == Some("pass");
        index += usize::from(pass);
        let arguments = if self.screen_at(code, index) == Some("(") {
            let start = index;
            index = self.group_end(code, index)?;
            let span = self.code_span(&code[start..index])?;
            self.validate_arguments(&span)?;
            Some(span)
        } else {
            None
        };
        let mut qualifiers = Contents::new(Site::UseQualifiers);
        let mut properties = Vec::new();
        // Unlike displayable properties, `use` accepts only `as` and `id`
        // after its arguments; its block has its own style properties.
        while matches!(self.screen_at(code, index), Some("as" | "id")) {
            properties.push(self.screen_property(line, &mut index, true, &mut qualifiers)?);
        }
        let body = if self.screen_at(code, index) == Some(":") {
            self.screen_end(line, index + 1)?;
            Some(self.screen_block(line, &mut Contents::new(Site::Use))?)
        } else {
            self.screen_end(line, index)?;
            self.index += 1;
            None
        };
        Ok(ScreenStatement::Use {
            target,
            expression,
            pass,
            arguments,
            properties,
            body,
        })
    }

    fn screen_properties(
        &self,
        line: &Line,
        mut index: usize,
        header: bool,
        contents: &mut Contents<'a>,
    ) -> Result<(Vec<ScreenProperty>, Ending), Diagnostic> {
        let mut properties = Vec::new();
        while index < line.code.len() {
            if header && self.screen_at(&line.code, index) == Some(":") {
                self.screen_end(line, index + 1)?;
                return Ok((properties, Ending::Block));
            }
            let property = self.screen_property(line, &mut index, header, contents)?;
            if property == ScreenProperty::Atl {
                if !header && !properties.is_empty() {
                    return self.error(
                        line.span.start,
                        "standalone 'at transform' requires its own property line",
                    );
                }
                properties.push(property);
                return Ok((properties, Ending::Atl));
            }
            properties.push(property);
        }
        Ok((properties, Ending::Line))
    }

    fn screen_property(
        &self,
        line: &Line,
        index: &mut usize,
        header: bool,
        contents: &mut Contents<'a>,
    ) -> Result<ScreenProperty, Diagnostic> {
        let name = line.code[*index].span.clone();
        let word = &self.source[name.clone()];
        *index += 1;
        if word == "at"
            && contents.site.accepts_property(word)
            && self.screen_at(&line.code, *index) == Some("transform")
            && self.screen_at(&line.code, *index + 1) == Some(":")
        {
            if contents.has_atl {
                return self.error(name.start, "duplicate screen ATL transform block");
            }
            self.screen_end(line, *index + 2)?;
            contents.has_atl = true;
            *index += 2;
            return Ok(ScreenProperty::Atl);
        }
        let tag = word == "tag" && contents.allows_docstring_and_tag && !header;
        let alias =
            word == "as" && matches!(contents.site, Site::Displayable(_) | Site::UseQualifiers);
        if !tag && !alias && !contents.site.accepts_property(word) {
            return self.error(
                name.start,
                format!("'{word}' is not a valid screen property or child here"),
            );
        }
        if !contents.properties.insert(word) {
            return self.error(name.start, format!("duplicate screen property '{word}'"));
        }
        if tag || alias {
            let value = self.screen_word(line, index, "expected screen tag or alias name")?;
            return Ok(if tag {
                ScreenProperty::Tag(value)
            } else {
                ScreenProperty::Alias(value)
            });
        }
        if word == "at" && contents.has_atl {
            return self.error(
                name.start,
                "screen 'at' property must precede its ATL block",
            );
        }
        let start = *index;
        loop {
            *index = simple_expression_end(self, &line.code, *index, true)?;
            if matches!(contents.site, Site::UseQualifiers) && word == "id" {
                break;
            }
            if self.screen_at(&line.code, *index) != Some(",") {
                break;
            }
            *index += 1;
            if matches!(self.screen_at(&line.code, *index), None | Some(":")) {
                break;
            }
        }
        let value = self.code_span(&line.code[start..*index])?;
        contents.has_arguments |= word == "arguments";
        Ok(ScreenProperty::Keyword { name, value })
    }

    fn screen_at<'b>(&'b self, code: &[Token], at: usize) -> Option<&'b str> {
        code.get(at).map(|token| self.text(token))
    }

    fn screen_offset(&self, line: &Line, index: usize) -> usize {
        line.code
            .get(index)
            .map_or(line.span.end, |token| token.span.start)
    }

    fn screen_word(
        &self,
        line: &Line,
        index: &mut usize,
        message: &str,
    ) -> Result<Span, Diagnostic> {
        let Some(token) = line.code.get(*index).filter(|token| self.word(token)) else {
            return self.error(self.screen_offset(line, *index), message);
        };
        *index += 1;
        Ok(token.span.clone())
    }

    fn screen_colon(&self, line: &Line, index: usize) -> Result<(), Diagnostic> {
        if self.screen_at(&line.code, index) == Some(":") {
            Ok(())
        } else {
            self.error(
                self.screen_offset(line, index),
                "expected ':' in screen statement",
            )
        }
    }

    fn screen_condition_colon(
        &self,
        line: &Line,
        expression_start: usize,
    ) -> Result<usize, Diagnostic> {
        let Some(colon) = self.top_level_keyword(&line.code[expression_start..], ":") else {
            return self.error(line.span.end, "expected ':' in screen statement");
        };
        let colon = expression_start + colon;
        self.screen_end(line, colon + 1)?;
        Ok(colon)
    }

    fn screen_end(&self, line: &Line, index: usize) -> Result<(), Diagnostic> {
        if index == line.code.len() {
            Ok(())
        } else {
            self.error(
                self.screen_offset(line, index),
                "unexpected text after screen statement",
            )
        }
    }

    fn screen_expression(&self, line: &Line, start: usize, end: usize) -> Result<Span, Diagnostic> {
        if start == end {
            return self.error(
                self.screen_offset(line, start),
                "expected screen expression",
            );
        }
        let span = self.code_span(&line.code[start..end])?;
        self.validate_expression(&span)?;
        Ok(span)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ending {
    Line,
    Block,
    Atl,
}
