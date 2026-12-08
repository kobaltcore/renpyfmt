//! Source grammar for initialization, Python, styles, and translations.
use std::collections::HashSet;

use super::media::simple_expression_end;
use super::{Line, Parser};
use crate::Diagnostic;
use crate::lexer::{decimal_value, lex};
use crate::syntax::init::{
    InitStatement, PythonSuite, StyleClause, StyleItem, StyleLine, TranslationStringItem,
};
use crate::syntax::{Comment, DeclarationKind, Span, StatementKind, Token, TokenKind};

impl Parser<'_> {
    pub(super) fn init_statement(
        &mut self,
        line: &Line,
    ) -> Result<Option<StatementKind>, Diagnostic> {
        let first = self.text(&line.code[0]);
        let statement = match first {
            "define" | "default" => {
                let statement = self.full_declaration(line)?;
                self.index += 1;
                statement
            }
            "$" => {
                let code = self.code_span(&line.code[1..])?;
                self.validate_python(
                    &self.source[code.clone()],
                    &code,
                    0,
                    ruff_python_parser::Mode::Module,
                    false,
                )?;
                self.index += 1;
                InitStatement::PythonLine { code }
            }
            "python" => {
                return self
                    .python_statement(line, 1)
                    .map(|statement| Some(StatementKind::Init(statement)));
            }
            "init" => {
                if line
                    .code
                    .get(1)
                    .is_some_and(|token| self.text(token) == "offset")
                {
                    if line.code.get(2).is_none_or(|token| self.text(token) != "=") {
                        return self.error(line.span.start, "expected '=' after init offset");
                    }
                    let (value, end) = self.integer(&line.code, 3)?;
                    let Some(value) = value else {
                        return self.error(line.span.end, "expected signed integer offset");
                    };
                    if end != line.code.len() {
                        return self.error(
                            line.code[end].span.start,
                            "unexpected text after init offset",
                        );
                    }
                    self.index += 1;
                    InitStatement::Offset { value }
                } else {
                    let (_, child_start) = self.integer(&line.code, 1)?;
                    if line
                        .code
                        .get(child_start)
                        .is_some_and(|token| self.text(token) == ":")
                    {
                        if child_start + 1 != line.code.len() {
                            return self
                                .error(line.span.start, "unexpected text after init header");
                        }
                        self.index += 1;
                        let body = self.body(line.indent, true)?;
                        InitStatement::Block {
                            header: line.span.clone(),
                            body,
                        }
                    } else {
                        let Some(child_token) = line.code.get(child_start) else {
                            return self.error(line.span.end, "expected init statement or block");
                        };
                        let child_line = Line {
                            indent: line.indent,
                            span: child_token.span.start..line.span.end,
                            code: line.code[child_start..].to_vec(),
                            trailing_comment: line.trailing_comment.clone(),
                            physical: line.physical.clone(),
                        };
                        let mut child = self.script_statement(&child_line)?;
                        if matches!(child.kind, StatementKind::Custom { .. }) {
                            return Ok(Some(child.kind));
                        }
                        child.trailing_comment = None;
                        if !inline_init_child(self.source, &child.kind) {
                            return self.error(child_line.code[0].span.start, "init expects a single statement; use an init block for this statement");
                        }
                        let prefix = line.code[0].span.start..line.code[child_start - 1].span.end;
                        InitStatement::Inline {
                            prefix,
                            child: Box::new(child),
                        }
                    }
                }
            }
            "rpy" => {
                let Some(mode) = line.code.get(1).map(|token| self.text(token)) else {
                    return self.error(line.span.end, "expected rpy directive");
                };
                match mode {
                    "monologue" => {
                        if line.code.len() != 3
                            || !matches!(self.text(&line.code[2]), "none" | "single" | "double")
                        {
                            return self.error(
                                line.span.start,
                                "rpy monologue expects none, single, or double",
                            );
                        }
                        self.monologue_delimiter = match self.text(&line.code[2]) {
                            "none" => "",
                            "single" => "\n",
                            _ => "\n\n",
                        };
                    }
                    "python" => {
                        let mut expect_name = true;
                        for token in &line.code[2..] {
                            if expect_name {
                                if !self.word(token) && self.text(token) != "3" {
                                    return self
                                        .error(token.span.start, "expected Python future name");
                                }
                            } else if self.text(token) != "," {
                                return self.error(
                                    token.span.start,
                                    "expected ',' between Python future names",
                                );
                            }
                            expect_name = !expect_name;
                        }
                        if expect_name {
                            return self.error(line.span.end, "expected Python future name");
                        }
                    }
                    _ => return self.error(line.span.start, "unknown rpy directive"),
                }
                self.index += 1;
                InitStatement::Directive {
                    tail: self.code_span(&line.code[1..])?,
                }
            }
            "style" => {
                return self
                    .style_statement(line, 1)
                    .map(|statement| Some(StatementKind::Init(statement)));
            }
            "translate" => {
                if line.code.len() < 4 || !self.name(&line.code[1]) {
                    return self.error(
                        line.span.start,
                        "expected translation language and identifier",
                    );
                }
                match self.text(&line.code[2]) {
                    "python" => {
                        return self
                            .python_statement(line, 3)
                            .map(|statement| Some(StatementKind::Init(statement)));
                    }
                    "style" => {
                        return self
                            .style_statement(line, 3)
                            .map(|statement| Some(StatementKind::Init(statement)));
                    }
                    "strings" => self.translation_strings(line)?,
                    _ => {
                        let last = line.code.last().unwrap();
                        if self.text(last) != ":"
                            || line.code[2..line.code.len() - 1].iter().any(|token| {
                                !self
                                    .text(token)
                                    .chars()
                                    .all(|ch| ch.is_alphanumeric() || ch == '_')
                            })
                        {
                            return self.error(
                                line.span.start,
                                "expected translation identifier followed by ':'",
                            );
                        }
                        let identifier = &line.code[2..line.code.len() - 1];
                        if identifier
                            .windows(2)
                            .any(|pair| pair[0].span.end != pair[1].span.start)
                        {
                            return self.error(
                                line.span.start,
                                "translation identifier may not contain whitespace",
                            );
                        }
                        self.index += 1;
                        let body = self.body(line.indent, true)?;
                        InitStatement::Block {
                            header: line.span.clone(),
                            body,
                        }
                    }
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(StatementKind::Init(statement)))
    }

    fn full_declaration(&self, line: &Line) -> Result<InitStatement, Diagnostic> {
        let code = &line.code;
        let define = self.text(&code[0]) == "define";
        let (priority, mut index) = self.integer(code, 1)?;
        if code.get(index).is_none_or(|token| !self.word(token)) {
            return self.error(line.span.start, "expected declaration target");
        }
        let start = code[index].span.start;
        index += 1;
        while code.get(index).is_some_and(|token| self.text(token) == ".") {
            index += 1;
            if code.get(index).is_none_or(|token| !self.word(token)) {
                return self.error(line.span.end, "expected name after '.'");
            }
            index += 1;
        }
        if define && code.get(index).is_some_and(|token| self.text(token) == "[") {
            let end = self.balanced_end(code, index)?;
            let expression = self.code_span(&code[index + 1..end - 1])?;
            self.validate_expression(&expression)?;
            index = end;
        }
        let target = start..code[index - 1].span.end;
        let operator_start = index;
        if define
            && code
                .get(index)
                .is_some_and(|token| matches!(self.text(token), "+" | "|"))
        {
            index += 1;
        }
        if code.get(index).is_none_or(|token| self.text(token) != "=") {
            return self.error(line.span.end, "expected declaration assignment operator");
        }
        if index > operator_start && code[index - 1].span.end != code[index].span.start {
            return self.error(
                code[index].span.start,
                "assignment operator must not contain whitespace",
            );
        }
        let operator = code[operator_start].span.start..code[index].span.end;
        let expression = self.code_span(&code[index + 1..])?;
        self.validate_expression(&expression)?;
        Ok(InitStatement::Declaration {
            kind: if define {
                DeclarationKind::Define
            } else {
                DeclarationKind::Default
            },
            priority,
            target,
            operator,
            expression,
        })
    }

    pub(super) fn integer(
        &self,
        code: &[Token],
        start: usize,
    ) -> Result<(Option<Span>, usize), Diagnostic> {
        let mut end = start;
        if code
            .get(end)
            .is_some_and(|token| matches!(self.text(token), "+" | "-"))
        {
            end += 1;
        }
        let digits = end;
        while code.get(end).is_some_and(|token| {
            self.text(token)
                .chars()
                .all(|ch| decimal_value(ch).is_some())
        }) {
            if end > start && code[end - 1].span.end != code[end].span.start {
                break;
            }
            end += 1;
        }
        if end == digits {
            return Ok((None, start));
        }
        Ok((Some(code[start].span.start..code[end - 1].span.end), end))
    }

    fn balanced_end(&self, code: &[Token], start: usize) -> Result<usize, Diagnostic> {
        let mut depth = 0;
        for (index, token) in code.iter().enumerate().skip(start) {
            match self.text(token) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(index + 1);
                    }
                }
                _ => {}
            }
        }
        self.error(code[start].span.start, "unclosed delimiter")
    }

    fn python_statement(
        &mut self,
        line: &Line,
        mut index: usize,
    ) -> Result<InitStatement, Diagnostic> {
        if line
            .code
            .get(index)
            .is_some_and(|token| self.text(token) == "early")
        {
            index += 1;
        }
        let hidden = line
            .code
            .get(index)
            .is_some_and(|token| self.text(token) == "hide");
        if hidden {
            index += 1;
        }
        if line
            .code
            .get(index)
            .is_some_and(|token| self.text(token) == "in")
        {
            index += 1;
            if line.code.get(index).is_none_or(|token| !self.name(token)) {
                return self.error(line.span.end, "expected Python store name");
            }
            index += 1;
            while line
                .code
                .get(index)
                .is_some_and(|token| self.text(token) == ".")
            {
                index += 1;
                if line.code.get(index).is_none_or(|token| !self.name(token)) {
                    return self.error(line.span.end, "expected name after '.'");
                }
                index += 1;
            }
        }
        if index + 1 != line.code.len() || self.text(&line.code[index]) != ":" {
            return self.error(line.span.start, "expected ':' after Python header");
        }
        self.index += 1;
        let first_code = self.lines[self.index..]
            .iter()
            .find(|candidate| !candidate.code.is_empty());
        let Some(first_code) = first_code.filter(|candidate| candidate.indent > line.indent) else {
            return self.error(line.span.end, "expected Python block");
        };
        let indent = first_code.indent;
        let begin = self.index;
        let mut end = begin;
        while end < self.lines.len() {
            let candidate = &self.lines[end];
            if candidate.code.is_empty() {
                let next = self.lines[end + 1..]
                    .iter()
                    .find(|candidate| !candidate.code.is_empty());
                if candidate.indent <= line.indent
                    && next.is_none_or(|candidate| candidate.indent <= line.indent)
                {
                    break;
                }
            } else if candidate.indent <= line.indent {
                break;
            }
            end += 1;
        }
        let first_offset = self.lines[begin].span.start;
        let start = physical_line_start(self.source, first_offset);
        let finish = self.lines.get(end).map_or(self.source.len(), |candidate| {
            physical_line_start(self.source, candidate.span.start)
        });
        let tokens = lex(&self.source[start..finish])?;
        let literals = tokens
            .into_iter()
            .filter(|token| token.kind == TokenKind::String)
            .map(|token| start + token.span.start..start + token.span.end)
            .collect();
        let suite = PythonSuite {
            span: start..finish,
            indent,
            literals,
        };
        // A wrapper gives Ruff a Python suite while retaining original byte
        // offsets and literal indentation for accurate source diagnostics.
        let wrapper = "if True:\n";
        let python = format!("{wrapper}{}", &self.source[suite.span.clone()]);
        self.validate_python(
            &python,
            &suite.span,
            wrapper.len(),
            ruff_python_parser::Mode::Module,
            hidden,
        )?;
        self.index = end;
        Ok(InitStatement::Python {
            header: line.span.clone(),
            suite,
        })
    }

    fn style_statement(
        &mut self,
        line: &Line,
        name_index: usize,
    ) -> Result<InitStatement, Diagnostic> {
        let Some(name) = line.code.get(name_index).filter(|token| self.word(token)) else {
            return self.error(line.span.end, "expected style name");
        };
        let prefix = line.code[0].span.start..line.code[name_index - 1].span.end;
        let has_body = self.text(line.code.last().unwrap()) == ":";
        let end = line.code.len() - usize::from(has_body);
        let mut seen = HashSet::new();
        let clauses = self.style_clauses(&line.code[name_index + 1..end], &mut seen)?;
        self.index += 1;
        let body = if has_body {
            let Some(indent) = self.lines[self.index..]
                .iter()
                .find(|candidate| !candidate.code.is_empty())
                .map(|candidate| candidate.indent)
                .filter(|indent| *indent > line.indent)
            else {
                return self.error(line.span.end, "expected style block");
            };
            let mut body = Vec::new();
            while let Some(candidate) = self.lines.get(self.index).cloned() {
                if candidate.code.is_empty() {
                    let next_indent = self.lines[self.index + 1..]
                        .iter()
                        .find(|line| !line.code.is_empty())
                        .map(|line| line.indent);
                    if candidate.indent < indent && next_indent.is_none_or(|next| next < indent) {
                        break;
                    }
                    body.push(StyleItem::Comment(Comment {
                        span: candidate.span,
                    }));
                } else {
                    if candidate.indent < indent {
                        break;
                    }
                    if candidate.indent > indent {
                        return self.error(
                            candidate.span.start,
                            "unexpected indentation in style block",
                        );
                    }
                    let clauses = self.style_clauses(&candidate.code, &mut seen)?;
                    body.push(StyleItem::Line(StyleLine {
                        clauses,
                        comment: candidate.trailing_comment,
                    }));
                }
                self.index += 1;
            }
            Some(body)
        } else {
            None
        };
        Ok(InitStatement::Style {
            prefix,
            name: name.span.clone(),
            clauses,
            body,
        })
    }

    fn style_clauses(
        &self,
        code: &[Token],
        seen: &mut HashSet<String>,
    ) -> Result<Vec<StyleClause>, Diagnostic> {
        let mut clauses = Vec::new();
        let mut index = 0;
        while index < code.len() {
            let keyword = self.text(&code[index]);
            if !self.name(&code[index]) {
                return self.error(code[index].span.start, "expected style clause");
            }
            if keyword == "clear" {
                clauses.push(StyleClause::Clear);
                index += 1;
                continue;
            }
            if matches!(keyword, "is" | "take" | "del") {
                let Some(value) = code.get(index + 1).filter(|token| {
                    if keyword == "is" {
                        self.word(token)
                    } else {
                        self.name(token)
                    }
                }) else {
                    return self.error(code[index].span.end, "expected style or property name");
                };
                if keyword == "del" && !style_property(self.text(value)) {
                    return self.error(value.span.start, "unknown style property");
                }
                if keyword != "del" && !seen.insert(keyword.to_string()) {
                    return self.error(code[index].span.start, "duplicate style clause");
                }
                clauses.push(StyleClause::Named {
                    keyword: keyword.to_string(),
                    value: value.span.clone(),
                });
                index += 2;
            } else {
                if keyword != "variant" && keyword != "properties" && !style_property(keyword) {
                    return self.error(
                        code[index].span.start,
                        format!("unknown style property '{keyword}'"),
                    );
                }
                if !seen.insert(keyword.to_string()) {
                    return self.error(
                        code[index].span.start,
                        "duplicate style property or variant",
                    );
                }
                let end = simple_expression_end(self, code, index + 1, true)?;
                let value = self.code_span(&code[index + 1..end])?;
                self.validate_expression(&value)?;
                if keyword == "variant" {
                    clauses.push(StyleClause::Named {
                        keyword: keyword.to_string(),
                        value,
                    });
                } else {
                    clauses.push(StyleClause::Property {
                        name: code[index].span.clone(),
                        value,
                    });
                }
                index = end;
            }
        }
        Ok(clauses)
    }

    fn translation_strings(&mut self, line: &Line) -> Result<InitStatement, Diagnostic> {
        if line.code.len() != 4 || self.text(&line.code[3]) != ":" {
            return self.error(line.span.start, "expected ':' after translate strings");
        }
        self.index += 1;
        let Some(indent) = self.lines[self.index..]
            .iter()
            .find(|candidate| !candidate.code.is_empty())
            .map(|candidate| candidate.indent)
            .filter(|indent| *indent > line.indent)
        else {
            return self.error(line.span.end, "expected translation strings block");
        };
        let mut body = Vec::new();
        let mut old = None;
        while let Some(candidate) = self.lines.get(self.index).cloned() {
            if candidate.code.is_empty() {
                let next_indent = self.lines[self.index + 1..]
                    .iter()
                    .find(|line| !line.code.is_empty())
                    .map(|line| line.indent);
                if candidate.indent < indent && next_indent.is_none_or(|next| next < indent) {
                    break;
                }
                body.push(TranslationStringItem::Comment(Comment {
                    span: candidate.span,
                }));
            } else {
                if candidate.indent < indent {
                    break;
                }
                if candidate.indent > indent {
                    return self.error(
                        candidate.span.start,
                        "unexpected indentation in translation strings",
                    );
                }
                let keyword = self.text(&candidate.code[0]);
                if (keyword == "old" && old.is_some())
                    || (keyword == "new" && old.is_none())
                    || !matches!(keyword, "old" | "new")
                {
                    return self.error(
                        candidate.span.start,
                        "expected paired old/new translation strings",
                    );
                }
                let expression = self.code_span(&candidate.code[1..])?;
                let source = &self.source[expression.clone()];
                let parsed = ruff_python_parser::parse_expression(source).map_err(|error| {
                    Diagnostic::at(
                        self.source,
                        expression.start + usize::from(error.location.start()),
                        format!("invalid translation string: {error}"),
                    )
                })?;
                let ruff_python_ast::Expr::StringLiteral(literal) = parsed.expr() else {
                    return self.error(expression.start, "expected a literal translation string");
                };
                old = (keyword == "old").then(|| !literal.value.is_empty());
                body.push(TranslationStringItem::String {
                    keyword: keyword.to_string(),
                    expression,
                    comment: candidate.trailing_comment,
                });
            }
            self.index += 1;
        }
        // The SDK silently accepts a final empty old string.
        if old == Some(true) {
            return self.error(line.span.end, "final old string is missing a translation");
        }
        Ok(InitStatement::TranslationStrings {
            header: line.span.clone(),
            body,
        })
    }
}

fn physical_line_start(source: &str, offset: usize) -> usize {
    source[..offset]
        .rfind(['\r', '\n'])
        .map_or(0, |index| index + 1)
}

fn style_property(name: &str) -> bool {
    // Metadata matches Ren'Py 8.6.2's style.prefixed_all_properties.
    const PREFIXES: &[&str] = &[
        "selected_hover_",
        "selected_idle_",
        "selected_insensitive_",
        "selected_activate_",
        "selected_",
        "hover_",
        "idle_",
        "insensitive_",
        "activate_",
        "",
    ];
    PREFIXES.iter().any(|prefix| {
        name.strip_prefix(prefix).is_some_and(|base| {
            include_str!("style_properties.txt")
                .lines()
                .any(|property| property == base)
        })
    })
}

// The inline form accepts one reference parser node. Constructs expanded to
// multiple statements by Ren'Py require an explicit init block instead.
fn inline_init_child(source: &str, statement: &StatementKind) -> bool {
    use crate::syntax::atl::AtlStatement;
    use crate::syntax::flow::FlowStatement;
    use crate::syntax::media::MediaStatement;
    match statement {
        StatementKind::Init(
            InitStatement::Offset { .. }
            | InitStatement::Directive { .. }
            | InitStatement::TranslationStrings { .. },
        ) => false,
        StatementKind::Init(InitStatement::Block { header, .. }) => {
            !source[header.clone()].starts_with("translate")
        }
        StatementKind::Init(
            InitStatement::Style { prefix, .. } | InitStatement::Python { header: prefix, .. },
        ) => !source[prefix.clone()].starts_with("translate"),
        StatementKind::Flow(FlowStatement::Call { .. } | FlowStatement::Menu { .. }) => false,
        StatementKind::Flow(FlowStatement::Conditional { branches }) => {
            branches.first().is_none_or(|branch| branch.keyword != "IF")
        }
        StatementKind::Media(MediaStatement::Display {
            transition: Some(_),
            ..
        })
        | StatementKind::Atl(AtlStatement::Display {
            header:
                MediaStatement::Display {
                    transition: Some(_),
                    ..
                },
            ..
        }) => false,
        StatementKind::Say { literal, .. } => {
            let literal = &source[literal.clone()];
            literal.starts_with('r')
                || !(literal.starts_with("\"\"\"")
                    || literal.starts_with("'''")
                    || literal.starts_with("```"))
        }
        _ => true,
    }
}
