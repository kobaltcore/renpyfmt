use super::*;
use crate::syntax::flow::{Branch, FlowStatement, MenuEntry};

impl Parser<'_> {
    pub(super) fn flow_statement(&mut self, line: &Line) -> Result<Option<Statement>, Diagnostic> {
        let first = self.text(&line.code[0]).to_string();
        let kind = match first.as_str() {
            "if" | "IF" => {
                let mut branches = Vec::new();
                let mut current = line.clone();
                let elif = if first == "IF" { "ELIF" } else { "elif" };
                let otherwise = if first == "IF" { "ELSE" } else { "else" };
                let mut leading_comments = Vec::new();
                loop {
                    let keyword = self.text(&current.code[0]).to_string();
                    let condition = if keyword == otherwise {
                        if current.code.len() != 2 || self.text(&current.code[1]) != ":" {
                            return self.error(current.span.start, "expected ':' after else");
                        }
                        None
                    } else {
                        Some(self.condition_header(&current)?)
                    };
                    self.index += 1;
                    let body = self.body(current.indent, true)?;
                    branches.push(Branch {
                        keyword: keyword.clone(),
                        condition,
                        leading_comments,
                        trailing_comment: current.trailing_comment,
                        body,
                    });
                    if keyword == otherwise {
                        break;
                    }
                    let mut next = self.index;
                    while self
                        .lines
                        .get(next)
                        .is_some_and(|line| line.code.is_empty())
                    {
                        next += 1;
                    }
                    let Some(candidate) = self.lines.get(next) else {
                        break;
                    };
                    if candidate.indent != line.indent
                        || !matches!(self.text(&candidate.code[0]), x if x == elif || x == otherwise)
                    {
                        break;
                    }
                    leading_comments = self.lines[self.index..next]
                        .iter()
                        .map(|line| Comment {
                            span: line.span.clone(),
                        })
                        .collect();
                    self.index = next;
                    current = self.lines[next].clone();
                }
                StatementKind::Flow(FlowStatement::Conditional { branches })
            }
            "while" => {
                let condition = self.condition_header(line)?;
                self.index += 1;
                let body = self.body(line.indent, true)?;
                StatementKind::Flow(FlowStatement::While { condition, body })
            }
            "label" => {
                let code = &line.code;
                if self.text(code.last().unwrap()) != ":" {
                    return self.error(line.span.start, "expected ':' after label header");
                }
                let mut end = code.len() - 1;
                let hide = end > 1 && self.text(&code[end - 1]) == "hide";
                if hide {
                    end -= 1;
                }
                let parameter_start = code[1..end]
                    .iter()
                    .position(|token| self.text(token) == "(")
                    .map(|i| i + 1);
                let name_end = parameter_start.unwrap_or(end);
                let name = self.label_name(&code[1..name_end])?;
                let parameters = if let Some(start) = parameter_start {
                    let span = code[start].span.start..code[end - 1].span.end;
                    self.validate_parameters(&span)?;
                    Some(span)
                } else {
                    None
                };
                if !self.source[name.clone()].starts_with('.') {
                    self.has_global_label = true;
                }
                self.index += 1;
                let body = self.body(line.indent, false)?;
                StatementKind::Label {
                    name,
                    parameters,
                    hide,
                    body,
                }
            }
            "jump" => {
                let expression = line
                    .code
                    .get(1)
                    .is_some_and(|token| self.text(token) == "expression");
                let code = &line.code[if expression { 2 } else { 1 }..];
                let target = if expression {
                    let span = self.code_span(code)?;
                    self.validate_simple_expression(code)?;
                    span
                } else {
                    self.label_name(code)?
                };
                self.index += 1;
                StatementKind::Jump { target, expression }
            }
            "call"
                if !line
                    .code
                    .get(1)
                    .is_some_and(|token| self.text(token) == "screen") =>
            {
                self.validate_call(&line.code)?;
                let tail = self.code_span(&line.code[1..])?;
                self.index += 1;
                StatementKind::Flow(FlowStatement::Call { tail })
            }
            "menu" => {
                let code = &line.code;
                if self.text(code.last().unwrap()) != ":" {
                    return self.error(line.span.start, "expected ':' after menu header");
                }
                let end = code.len() - 1;
                let args_start = code[1..end]
                    .iter()
                    .position(|token| self.text(token) == "(")
                    .map(|i| i + 1);
                let name_end = args_start.unwrap_or(end);
                let name = if name_end > 1 {
                    Some(self.label_name(&code[1..name_end])?)
                } else {
                    None
                };
                if name
                    .as_ref()
                    .is_some_and(|name| !self.source[name.clone()].starts_with('.'))
                {
                    self.has_global_label = true;
                }
                let arguments = if let Some(start) = args_start {
                    let span = code[start].span.start..code[end - 1].span.end;
                    self.validate_arguments(&span)?;
                    Some(span)
                } else {
                    None
                };
                self.index += 1;
                let entries = self.menu_body(line.indent)?;
                StatementKind::Flow(FlowStatement::Menu {
                    name,
                    arguments,
                    entries,
                })
            }
            "elif" | "else" | "ELIF" | "ELSE" => {
                return self.error(line.span.start, "conditional clause without matching if");
            }
            _ => return Ok(None),
        };
        Ok(Some(Statement {
            span: line.span.clone(),
            kind,
            trailing_comment: if first == "if" || first == "IF" {
                None
            } else {
                line.trailing_comment.clone()
            },
        }))
    }

    pub(super) fn body(
        &mut self,
        parent_indent: usize,
        required: bool,
    ) -> Result<Vec<Item>, Diagnostic> {
        let code_indent = self.lines[self.index..]
            .iter()
            .find(|line| !line.code.is_empty())
            .map(|line| line.indent);
        let comment_indent = self.lines.get(self.index).map(|line| line.indent);
        let indent = code_indent
            .filter(|indent| *indent > parent_indent)
            .or_else(|| comment_indent.filter(|indent| *indent > parent_indent));
        if let Some(indent) = indent {
            let body = self.items(indent)?;
            if required && !body.iter().any(|item| matches!(item, Item::Statement(_))) {
                return self.error(
                    self.lines
                        .get(self.index.saturating_sub(1))
                        .map_or(0, |line| line.span.start),
                    "expected a non-empty indented block",
                );
            }
            Ok(body)
        } else if required {
            self.error(
                self.lines
                    .get(self.index)
                    .map_or(self.source.len(), |line| line.span.start),
                "expected an indented block",
            )
        } else {
            Ok(Vec::new())
        }
    }

    fn condition_header(&self, line: &Line) -> Result<Span, Diagnostic> {
        if line.code.len() < 3 || self.text(line.code.last().unwrap()) != ":" {
            return self.error(line.span.start, "expected condition followed by ':'");
        }
        let span = self.code_span(&line.code[1..line.code.len() - 1])?;
        self.validate_expression(&span)?;
        Ok(span)
    }

    pub(super) fn code_span(&self, code: &[Token]) -> Result<Span, Diagnostic> {
        match (code.first(), code.last()) {
            (Some(first), Some(last)) => Ok(first.span.start..last.span.end),
            _ => self.error(self.source.len(), "expected expression or name"),
        }
    }

    pub(super) fn validate_parameters(&self, span: &Span) -> Result<(), Diagnostic> {
        let source = format!(
            "def __renpyfmt__{}:\n    pass\n",
            &self.source[span.clone()]
        );
        let parsed = ruff_python_parser::parse_module(&source).map_err(|error| {
            Diagnostic::at(
                self.source,
                span.start,
                format!("invalid label parameters: {error}"),
            )
        })?;
        let [ruff_python_ast::Stmt::FunctionDef(function)] = parsed.syntax().body.as_slice() else {
            return self.error(span.start, "expected a parameter list");
        };
        if function
            .parameters
            .iter_non_variadic_params()
            .any(|parameter| parameter.parameter.annotation.is_some())
            || function
                .parameters
                .vararg
                .as_ref()
                .is_some_and(|parameter| parameter.annotation.is_some())
            || function
                .parameters
                .kwarg
                .as_ref()
                .is_some_and(|parameter| parameter.annotation.is_some())
        {
            return self.error(
                span.start,
                "Ren'Py label parameters do not support annotations",
            );
        }
        let mut names = std::collections::HashSet::new();
        for parameter in function
            .parameters
            .iter_non_variadic_params()
            .map(|parameter| &parameter.parameter)
            .chain(
                function
                    .parameters
                    .vararg
                    .iter()
                    .map(|parameter| parameter.as_ref()),
            )
            .chain(
                function
                    .parameters
                    .kwarg
                    .iter()
                    .map(|parameter| parameter.as_ref()),
            )
        {
            if !names.insert(parameter.name.as_str()) {
                return self.error(span.start, "duplicate label parameter");
            }
        }
        Ok(())
    }

    pub(super) fn validate_arguments(&self, span: &Span) -> Result<(), Diagnostic> {
        if !self.source[span.clone()].starts_with('(') || !self.source[span.clone()].ends_with(')')
        {
            return self.error(span.start, "expected parenthesized arguments");
        }
        let source = format!("__renpyfmt__{}", &self.source[span.clone()]);
        let parsed = ruff_python_parser::parse_expression(&source).map_err(|error| {
            Diagnostic::at(
                self.source,
                span.start,
                format!("invalid call arguments: {error}"),
            )
        })?;
        if !matches!(&*parsed.syntax().body, ruff_python_ast::Expr::Call(_)) {
            return self.error(span.start, "expected call arguments");
        }
        Ok(())
    }

    pub(super) fn validate_simple_expression(&self, code: &[Token]) -> Result<(), Diagnostic> {
        if code.is_empty() {
            return self.error(self.source.len(), "expected simple expression");
        }
        let end = media::simple_expression_end(self, code, 0, true)?;
        if end != code.len() {
            return self.error(
                code[end].span.start,
                "unexpected text after simple expression",
            );
        }
        Ok(())
    }

    fn validate_call(&self, code: &[Token]) -> Result<(), Diagnostic> {
        let mut end = code.len();
        if let Some(from) = self.top_level_keyword(code, "from") {
            self.label_name(&code[from + 1..])?;
            end = from;
        }
        let expression = code
            .get(1)
            .is_some_and(|token| self.text(token) == "expression");
        let start = if expression { 2 } else { 1 };
        if start >= end {
            return self.error(code[0].span.end, "expected call target");
        }
        let mut arguments = None;
        let mut target_end = end;
        if expression {
            if let Some(pass) = self.top_level_keyword(&code[..end], "pass") {
                target_end = pass;
                if pass + 1 < end {
                    arguments = Some(self.code_span(&code[pass + 1..end])?);
                }
            }
            self.validate_simple_expression(&code[start..target_end])?;
        } else {
            if let Some(index) = code[start..end]
                .iter()
                .position(|token| self.text(token) == "(" || self.text(token) == "pass")
            {
                target_end = start + index;
                let argument_start =
                    target_end + usize::from(self.text(&code[target_end]) == "pass");
                if argument_start < end {
                    arguments = Some(self.code_span(&code[argument_start..end])?);
                }
            }
            self.label_name(&code[start..target_end])?;
        }
        if let Some(arguments) = arguments {
            self.validate_arguments(&arguments)?;
        }
        Ok(())
    }

    pub(super) fn top_level_keyword(&self, code: &[Token], keyword: &str) -> Option<usize> {
        let mut depth = 0usize;
        for (index, token) in code.iter().enumerate() {
            match self.text(token) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                text if depth == 0 && text == keyword => return Some(index),
                _ => {}
            }
        }
        None
    }

    fn menu_body(&mut self, parent_indent: usize) -> Result<Vec<MenuEntry>, Diagnostic> {
        let indent = self.lines[self.index..]
            .iter()
            .find(|line| !line.code.is_empty())
            .filter(|line| line.indent > parent_indent)
            .map(|line| line.indent)
            .ok_or_else(|| {
                Diagnostic::at(self.source, self.source.len(), "expected menu choices")
            })?;
        let mut entries = Vec::new();
        let mut has_choice = false;
        let mut has_caption = false;
        let mut has_say = false;
        while let Some(line) = self.lines.get(self.index).cloned() {
            if line.code.is_empty() {
                if line.indent < indent {
                    break;
                }
                entries.push(MenuEntry::Comment(Comment { span: line.span }));
                self.index += 1;
                continue;
            }
            if line.indent < indent {
                break;
            }
            if line.indent > indent {
                return self.error(line.span.start, "unexpected indentation in menu");
            }
            let code = &line.code;
            let first = self.text(&code[0]);
            if matches!(first, "with" | "set") {
                let expression = self.code_span(&code[1..])?;
                self.validate_simple_expression(&code[1..])?;
                entries.push(MenuEntry::Clause {
                    keyword: first.into(),
                    expression,
                    trailing_comment: line.trailing_comment,
                });
                self.index += 1;
                continue;
            }
            if code[0].kind != TokenKind::String {
                if has_say || has_caption {
                    return self.error(
                        line.span.start,
                        "only one say caption may exist, without string captions",
                    );
                }
                let say = self.say(code)?;
                has_say = true;
                entries.push(MenuEntry::Caption {
                    say: Box::new(say),
                    trailing_comment: line.trailing_comment,
                });
                self.index += 1;
                continue;
            }
            self.validate_dialogue_literal(&code[0])?;
            if code.len() == 1 {
                if has_say && self.text(&code[0]).len() > 2 {
                    return self.error(
                        line.span.start,
                        "captions and say menuitems may not coexist",
                    );
                }
                has_caption = true;
                entries.push(MenuEntry::Caption {
                    say: Box::new(StatementKind::Say {
                        speaker: None,
                        attributes: None,
                        temporary_attributes: None,
                        literal: code[0].span.clone(),
                        suffix: None,
                    }),
                    trailing_comment: line.trailing_comment,
                });
                self.index += 1;
                continue;
            }
            if self.text(code.last().unwrap()) != ":" {
                return self.error(line.span.start, "expected ':' after menu choice");
            }
            let end = code.len() - 1;
            let condition_index = self.top_level_keyword(&code[..end], "if");
            let args_end = condition_index.unwrap_or(end);
            let arguments = if args_end > 1 {
                let span = self.code_span(&code[1..args_end])?;
                self.validate_arguments(&span)?;
                Some(span)
            } else {
                None
            };
            let condition = if let Some(index) = condition_index {
                let span = self.code_span(&code[index + 1..end])?;
                self.validate_expression(&span)?;
                Some(span)
            } else {
                None
            };
            self.index += 1;
            let body = self.body(indent, true)?;
            has_choice = true;
            entries.push(MenuEntry::Choice {
                literal: code[0].span.clone(),
                arguments,
                condition,
                trailing_comment: line.trailing_comment,
                body,
            });
        }
        if !has_choice {
            return self.error(self.source.len(), "menu does not contain any choices");
        }
        Ok(entries)
    }
}
