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
                let end = code.len() - 1;
                let mut index = self.label_target_end(code, 1)?;
                let name = self.label_name(&code[1..index])?;
                let parameters = if code.get(index).is_some_and(|token| self.text(token) == "(") {
                    let next = self.group_end(code, index)?;
                    let span = code[index].span.start..code[next - 1].span.end;
                    self.validate_parameters(&span)?;
                    index = next;
                    Some(span)
                } else {
                    None
                };
                let hide = code
                    .get(index)
                    .is_some_and(|token| self.text(token) == "hide");
                index += usize::from(hide);
                if index != end {
                    return self.error(line.span.start, "unexpected text after label header");
                }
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
                let (indent, entries) = self.menu_body(line.indent)?;
                StatementKind::Flow(FlowStatement::Menu {
                    name,
                    arguments,
                    indent,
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
            indent: line.indent,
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

    pub(super) fn signature_parts(&self, span: &Span) -> Result<Vec<Vec<Token>>, Diagnostic> {
        let mut code = crate::lexer::lex(&self.source[span.clone()])?;
        for token in &mut code {
            token.span = token.span.start + span.start..token.span.end + span.start;
        }
        code.retain(|token| {
            !matches!(
                token.kind,
                TokenKind::Whitespace
                    | TokenKind::Newline
                    | TokenKind::Continuation
                    | TokenKind::Comment
            )
        });
        if code.len() < 2 || self.text(&code[0]) != "(" || self.group_end(&code, 0)? != code.len() {
            return self.error(span.start, "expected one parenthesized signature");
        }
        let mut parts = vec![Vec::new()];
        let mut depth = 0usize;
        for token in &code[1..code.len() - 1] {
            match self.text(token) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                "," if depth == 0 => {
                    parts.push(Vec::new());
                    continue;
                }
                _ => {}
            }
            parts.last_mut().unwrap().push(token.clone());
        }
        if parts.last().is_some_and(Vec::is_empty) {
            parts.pop();
        }
        if parts.iter().any(Vec::is_empty) {
            return self.error(span.start, "empty signature entry");
        }
        Ok(parts)
    }

    pub(super) fn validate_parameters(&self, span: &Span) -> Result<(), Diagnostic> {
        let parts = self.signature_parts(span)?;
        let mut names = std::collections::HashSet::new();
        let mut slash = false;
        let mut star = false;
        let mut default = false;
        let mut missing_keyword = false;
        for (index, part) in parts.iter().enumerate() {
            if part.len() == 1 && self.text(&part[0]) == "/" {
                if slash || star || names.is_empty() {
                    return self.error(part[0].span.start, "invalid positional-only separator");
                }
                slash = true;
                continue;
            }
            let stars = part
                .iter()
                .take_while(|token| self.text(token) == "*")
                .count();
            if stars > 2 {
                return self.error(part[0].span.start, "invalid parameter stars");
            }
            if stars > 0 {
                if stars == 1 && star {
                    return self.error(part[0].span.start, "* may appear only once");
                }
                if stars == 2 && index + 1 != parts.len() {
                    return self.error(part[0].span.start, "**kwargs must be the final parameter");
                }
                star = true;
                default = false;
                if stars == 1 && part.len() == 1 {
                    missing_keyword = true;
                    continue;
                }
                if part.len() != stars + 1 {
                    return self.error(
                        part[0].span.start,
                        "variadic parameters cannot have defaults or annotations",
                    );
                }
            } else {
                missing_keyword = false;
            }
            let Some(name) = part.get(stars).filter(|token| self.name(token)) else {
                return self.error(part[0].span.start, "expected parameter name");
            };
            if !names.insert(self.text(name)) {
                return self.error(name.span.start, "duplicate parameter name");
            }
            if stars > 0 {
                continue;
            }
            if part.len() > 1 {
                if self.text(&part[1]) != "=" {
                    return self.error(
                        part[1].span.start,
                        "expected parameter default, annotations are not supported",
                    );
                }
                let value = self.code_span(&part[2..])?;
                self.validate_expression(&value)?;
                default = true;
            } else if default && !star {
                return self.error(name.span.start, "non-default parameter follows a default");
            }
        }
        if missing_keyword {
            return self.error(
                span.start,
                "a bare * must be followed by a keyword-only parameter",
            );
        }
        Ok(())
    }

    pub(super) fn validate_arguments(&self, span: &Span) -> Result<(), Diagnostic> {
        let parts = self.signature_parts(span)?;
        let mut keyword = false;
        let mut names = std::collections::HashSet::new();
        for part in parts {
            let stars = part
                .iter()
                .take_while(|token| self.text(token) == "*")
                .count();
            if stars > 2 {
                return self.error(part[0].span.start, "invalid starred argument");
            }
            let value_start = if stars > 0 {
                stars
            } else if part.len() > 1
                && self.word(&part[0])
                && self.text(&part[1]) == "="
                && part.get(2).is_none_or(|token| self.text(token) != "=")
            {
                if !names.insert(self.text(&part[0])) {
                    return self.error(part[0].span.start, "repeated keyword argument");
                }
                keyword = true;
                2
            } else {
                if keyword {
                    return self.error(
                        part[0].span.start,
                        "positional argument follows keyword argument",
                    );
                }
                0
            };
            let value = self.code_span(&part[value_start..])?;
            self.validate_expression(&value)?;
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

    pub(super) fn label_target_end(
        &self,
        code: &[Token],
        start: usize,
    ) -> Result<usize, Diagnostic> {
        let mut index = start;
        if code.get(index).is_some_and(|token| self.text(token) == ".") {
            index += 1;
        } else {
            if !code.get(index).is_some_and(|token| self.name(token)) {
                return self.error(
                    code.get(index)
                        .map_or(self.source.len(), |token| token.span.start),
                    "expected label name",
                );
            }
            index += 1;
            if !code.get(index).is_some_and(|token| self.text(token) == ".") {
                return Ok(index);
            }
            index += 1;
        }
        if !code.get(index).is_some_and(|token| self.name(token)) {
            return self.error(
                code.get(index)
                    .map_or(self.source.len(), |token| token.span.start),
                "expected local label name",
            );
        }
        Ok(index + 1)
    }

    fn validate_call(&self, code: &[Token]) -> Result<(), Diagnostic> {
        let expression = code
            .get(1)
            .is_some_and(|token| self.text(token) == "expression");
        let mut index = if expression {
            media::simple_expression_end(self, code, 2, true)?
        } else {
            let end = self.label_target_end(code, 1)?;
            self.label_name(&code[1..end])?;
            end
        };
        if code
            .get(index)
            .is_some_and(|token| self.text(token) == "pass")
        {
            index += 1;
        }
        if code.get(index).is_some_and(|token| self.text(token) == "(") {
            let end = self.group_end(code, index)?;
            self.validate_arguments(&(code[index].span.start..code[end - 1].span.end))?;
            index = end;
        }
        if code
            .get(index)
            .is_some_and(|token| self.text(token) == "from")
        {
            self.label_name(&code[index + 1..])?;
            return Ok(());
        }
        if index != code.len() {
            return self.error(code[index].span.start, "unexpected text after call");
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

    fn empty_dialogue_literal(&self, token: &Token) -> bool {
        let text = self
            .text(token)
            .strip_prefix('r')
            .unwrap_or(self.text(token));
        if text.len() < 2 {
            return false;
        }
        // Ren'Py collapses whitespace to a space; it does not strip it.
        text.len() == 2
    }

    fn menu_body(&mut self, parent_indent: usize) -> Result<(usize, Vec<MenuEntry>), Diagnostic> {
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
            let say_caption = self.say(code).ok().filter(|say| {
                matches!(
                    say,
                    StatementKind::Say {
                        speaker: Some(_),
                        ..
                    }
                )
            });
            if let Some(say) = say_caption {
                if has_say || has_caption {
                    return self.error(
                        line.span.start,
                        "only one say caption may exist, without string captions",
                    );
                }
                if let StatementKind::Say { literal, .. } = &say {
                    let token = code.iter().find(|token| token.span == *literal).unwrap();
                    if self.monologue_parts(token) > 1 {
                        return self
                            .error(token.span.start, "monologue mode cannot be used in a menu");
                    }
                }
                has_say = true;
                entries.push(MenuEntry::Caption {
                    say: Box::new(say),
                    trailing_comment: line.trailing_comment,
                });
                self.index += 1;
                continue;
            }
            if code[0].kind != TokenKind::String {
                return self.error(line.span.start, "expected menu caption or choice");
            }
            self.validate_dialogue_literal(&code[0])?;
            let literal = self
                .text(&code[0])
                .strip_prefix('r')
                .unwrap_or(self.text(&code[0]));
            if literal.starts_with("\"\"\"")
                || literal.starts_with("'''")
                || literal.starts_with("```")
            {
                return self.error(
                    code[0].span.start,
                    "menu choices and narrator captions require a single-quoted string",
                );
            }
            if code.len() == 1 {
                if has_say && !self.empty_dialogue_literal(&code[0]) {
                    return self.error(
                        line.span.start,
                        "captions and say menuitems may not coexist",
                    );
                }
                has_caption |= !self.empty_dialogue_literal(&code[0]);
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
        Ok((indent, entries))
    }
}
