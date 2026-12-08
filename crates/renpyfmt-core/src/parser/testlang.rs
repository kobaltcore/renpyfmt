//! Built-in test grammar from Ren'Py's renpy/test/testparser.py.
use std::collections::HashSet;

use super::media::simple_expression_end;
use super::{Line, Parser};
use crate::Diagnostic;
use crate::syntax::testlang::{
    ActionClause, ActionKind, BranchKind, Condition, HookKind, PropertyKind, Selector,
    SelectorClause, TestStatement, Wait,
};
use crate::syntax::{Item, Span, StatementKind, Token, TokenKind};

impl Parser<'_> {
    pub(super) fn test_statement(
        &mut self,
        line: &Line,
    ) -> Result<Option<StatementKind>, Diagnostic> {
        if matches!(self.text(&line.code[0]), "testcase" | "testsuite") {
            self.test_declaration(line).map(Some)
        } else {
            Ok(None)
        }
    }

    fn test_declaration(&mut self, line: &Line) -> Result<StatementKind, Diagnostic> {
        let suite = self.text(&line.code[0]) == "testsuite";
        let mut cursor = TestCursor::new(self, line);
        let name = cursor.name()?;
        cursor.header_end()?;

        let block = if suite {
            TestBlock::Suite
        } else {
            TestBlock::Case
        };
        let body = self.test_body(line, block)?;
        Ok(StatementKind::Test(if suite {
            TestStatement::Suite { name, body }
        } else {
            TestStatement::Case { name, body }
        }))
    }

    fn test_body(&mut self, line: &Line, block: TestBlock) -> Result<Vec<Item>, Diagnostic> {
        let mut statements_started = false;
        let mut hooks = HashSet::new();
        let mut conditional_open = false;
        self.nested_items(line, |parser, child| {
            let first = parser.text(&child.code[0]);
            let property = match (block, first) {
                (TestBlock::Suite | TestBlock::Case | TestBlock::Hook, "xfail") => {
                    Some(PropertyKind::Xfail)
                }
                (TestBlock::Suite | TestBlock::Case, "enabled") => Some(PropertyKind::Enabled),
                (TestBlock::Suite | TestBlock::Case, "only") => Some(PropertyKind::Only),
                (TestBlock::Suite | TestBlock::Case, "description") => {
                    Some(PropertyKind::Description)
                }
                (TestBlock::Hook, "depth") => Some(PropertyKind::Depth),
                _ => None,
            };
            let parameter =
                matches!(block, TestBlock::Suite | TestBlock::Case) && first == "parameter";
            if property.is_some() || parameter {
                let mut cursor = TestCursor::new(parser, child);
                if statements_started {
                    return parser
                        .error(child.span.start, "test properties must precede statements");
                }
                let statement = if let Some(kind) = property {
                    let value = cursor.expression(true)?;
                    TestStatement::Property { kind, value }
                } else {
                    cursor.parameter()?
                };
                cursor.end()?;
                parser.index += 1;
                return Ok(StatementKind::Test(statement));
            }
            statements_started = true;

            if block == TestBlock::Suite {
                if matches!(first, "testcase" | "testsuite") {
                    return parser.test_declaration(child);
                }
                return parser.test_hook(child, &mut hooks);
            }

            if matches!(first, "elif" | "else") && !conditional_open {
                return parser.error(child.span.start, "test branch requires a preceding if");
            }
            conditional_open = matches!(first, "if" | "elif");
            parser.test_command(child)
        })
    }

    fn test_hook(
        &mut self,
        line: &Line,
        hooks: &mut HashSet<HookKind>,
    ) -> Result<StatementKind, Diagnostic> {
        let mut cursor = TestCursor::new(self, line);
        let kind = match self.text(&line.code[0]) {
            "setup" => HookKind::Setup,
            "teardown" => HookKind::Teardown,
            "before" if cursor.take("testsuite") => HookKind::BeforeSuite,
            "before" if cursor.take("testcase") => HookKind::BeforeCase,
            "after" if cursor.take("testcase") => HookKind::AfterCase,
            "after" if cursor.take("testsuite") => HookKind::AfterSuite,
            _ => {
                return self.error(
                    line.span.start,
                    "expected a test declaration or a testsuite hook",
                );
            }
        };
        cursor.header_end()?;
        if !hooks.insert(kind) {
            return self.error(line.span.start, "duplicate testsuite hook");
        }
        let body = self.test_body(line, TestBlock::Hook)?;
        Ok(StatementKind::Test(TestStatement::Hook { kind, body }))
    }

    fn test_command(&mut self, line: &Line) -> Result<StatementKind, Diagnostic> {
        let first = self.text(&line.code[0]);
        let mut cursor = TestCursor::new(self, line);
        let statement = match first {
            "if" | "elif" | "else" => {
                let kind = match first {
                    "if" => BranchKind::If,
                    "elif" => BranchKind::Elif,
                    _ => BranchKind::Else,
                };
                let condition = (kind != BranchKind::Else)
                    .then(|| cursor.condition())
                    .transpose()?;
                cursor.header_end()?;
                let body = self.test_body(line, TestBlock::Command)?;
                return Ok(StatementKind::Test(TestStatement::Branch {
                    kind,
                    condition,
                    body,
                }));
            }
            "while" => {
                let condition = cursor.condition()?;
                cursor.header_end()?;
                let body = self.test_body(line, TestBlock::Command)?;
                return Ok(StatementKind::Test(TestStatement::While {
                    condition,
                    body,
                }));
            }
            "for" => {
                let start = cursor.index;
                cursor.expression(false)?;
                while cursor.take(",") {
                    cursor.expression(false)?;
                }
                let pattern = cursor.span_from(start);
                cursor.require("in")?;
                let iterable = cursor.expression(true)?;
                cursor.header_end()?;
                let body = self.test_body(line, TestBlock::Command)?;
                return Ok(StatementKind::Test(TestStatement::For {
                    pattern,
                    iterable,
                    body,
                }));
            }
            "python" | "$" => {
                if first == "python" {
                    cursor.take("hide");
                    cursor.header_end()?;
                }
                return self.init_statement(line).map(Option::unwrap);
            }
            "pass" => TestStatement::Pass,
            "exit" => TestStatement::Exit,
            "break" => TestStatement::Break,
            "continue" => TestStatement::Continue,
            "assert" => {
                let condition = cursor.condition()?;
                let mut clauses = Vec::new();
                loop {
                    if cursor.take("timeout") {
                        clauses.push(ActionClause::Timeout(cursor.expression(true)?));
                    } else if cursor.take("xfail") {
                        clauses.push(ActionClause::Xfail(cursor.expression(true)?));
                    } else {
                        break;
                    }
                }
                TestStatement::Assert { condition, clauses }
            }
            "drag" => {
                let from = cursor.action_clauses(None)?;
                cursor.require("to")?;
                let to = cursor.action_clauses(None)?;
                TestStatement::Drag { from, to }
            }
            _ => {
                let kind = match first {
                    "advance" => ActionKind::Advance,
                    "click" => ActionKind::Click,
                    "keysym" => ActionKind::Keysym,
                    "move" => ActionKind::Move,
                    "pause" => ActionKind::Pause,
                    "run" => ActionKind::Run,
                    "scroll" => ActionKind::Scroll,
                    "skip" => ActionKind::Skip,
                    "type" => ActionKind::Type,
                    "screenshot" => ActionKind::Screenshot,
                    _ => return self.error(line.span.start, "expected a built-in test statement"),
                };
                cursor.action(kind)?
            }
        };
        cursor.end()?;
        self.index += 1;
        Ok(StatementKind::Test(statement))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TestBlock {
    Suite,
    Case,
    Hook,
    Command,
}

struct TestCursor<'a, 'source> {
    parser: &'a Parser<'source>,
    line: &'a Line,
    index: usize,
}

impl<'a, 'source> TestCursor<'a, 'source> {
    fn new(parser: &'a Parser<'source>, line: &'a Line) -> Self {
        Self {
            parser,
            line,
            index: 1,
        }
    }

    fn token(&self) -> Option<&'a Token> {
        self.line.code.get(self.index)
    }

    fn at(&self, expected: &str) -> bool {
        self.token()
            .is_some_and(|token| self.parser.text(token) == expected)
    }

    fn take(&mut self, expected: &str) -> bool {
        if self.at(expected) {
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn require(&mut self, expected: &str) -> Result<(), Diagnostic> {
        if self.take(expected) {
            Ok(())
        } else {
            self.error(format!("expected '{expected}' in test statement"))
        }
    }

    fn error<T>(&self, message: impl Into<String>) -> Result<T, Diagnostic> {
        self.parser.error(
            self.token()
                .map_or(self.line.span.end, |token| token.span.start),
            message,
        )
    }

    fn end(&self) -> Result<(), Diagnostic> {
        if self.token().is_none() {
            Ok(())
        } else {
            self.error("unexpected text in test statement")
        }
    }

    fn header_end(&mut self) -> Result<(), Diagnostic> {
        self.require(":")?;
        self.end()
    }

    fn span_from(&self, start: usize) -> Span {
        self.line.code[start].span.start..self.line.code[self.index - 1].span.end
    }

    fn expression(&mut self, operators: bool) -> Result<Span, Diagnostic> {
        let start = self.index;
        self.index = simple_expression_end(self.parser, &self.line.code, start, operators)?;
        Ok(self.span_from(start))
    }

    fn name(&mut self) -> Result<Span, Diagnostic> {
        let Some(token) = self.token().filter(|token| self.parser.name(token)) else {
            return self.error("expected a name");
        };
        self.index += 1;
        Ok(token.span.clone())
    }

    fn label(&mut self) -> Result<Span, Diagnostic> {
        let start = self.index;
        self.index = self.parser.label_target_end(&self.line.code, start)?;
        self.parser.label_name(&self.line.code[start..self.index])
    }

    fn string(&mut self) -> Option<Span> {
        let token = self
            .token()
            .filter(|token| token.kind == TokenKind::String)?;
        let text = self.parser.text(token);
        let literal = text.strip_prefix('r').unwrap_or(text);
        if !literal.starts_with(['"', '\'', '`'])
            || ["\"\"\"", "'''", "```"]
                .into_iter()
                .any(|quote| literal.starts_with(quote))
        {
            return None;
        }
        self.index += 1;
        Some(token.span.clone())
    }

    fn parameter(&mut self) -> Result<TestStatement, Diagnostic> {
        let mut names = Vec::new();
        if self.take("(") {
            while !self.take(")") {
                if self.take(",") {
                    continue;
                }
                names.push(self.name()?);
            }
        } else {
            names.push(self.name()?);
        }
        if names.is_empty() {
            return self.error("expected at least one test parameter name");
        }
        let distinct: HashSet<_> = names
            .iter()
            .map(|span| &self.parser.source[span.clone()])
            .collect();
        if distinct.len() != names.len() {
            return self.error("test parameter names must be unique");
        }
        self.require("=")?;
        let values = self.expression(true)?;
        Ok(TestStatement::Parameter { names, values })
    }

    fn selector(&mut self) -> Result<(Selector, bool), Diagnostic> {
        let mut clauses = Vec::new();
        let mut pattern = false;
        let mut displayable = false;
        loop {
            let clause = if self.take("screen") {
                displayable = true;
                SelectorClause::Screen(self.expression(false)?)
            } else if self.take("id") {
                displayable = true;
                SelectorClause::Id(self.expression(false)?)
            } else if self.take("layer") {
                SelectorClause::Layer(self.expression(false)?)
            } else if self.take("focused") {
                SelectorClause::Focused
            } else if self.at("text") || self.at("expression") {
                if pattern {
                    return self.error("a test selector can have only one text pattern");
                }
                pattern = true;
                let text_keyword = self.at("text");
                self.index += 1;
                let expression = self.expression(false)?;
                if text_keyword {
                    SelectorClause::Text(expression)
                } else {
                    SelectorClause::Expression(expression)
                }
            } else if self.take("raw") {
                SelectorClause::Raw
            } else if let Some(text) = self.string() {
                if pattern {
                    return self.error("a test selector can have only one text pattern");
                }
                pattern = true;
                SelectorClause::Pattern(text)
            } else {
                break;
            };
            clauses.push(clause);
        }
        if pattern && displayable {
            return self.error("a text pattern cannot be combined with a screen or id");
        }
        Ok((Selector { clauses }, pattern || displayable))
    }

    fn condition(&mut self) -> Result<Condition, Diagnostic> {
        if self.take("not") {
            return Ok(Condition::Not(Box::new(self.condition()?)));
        }
        let left = if self.take("(") {
            let inner = self.condition()?;
            self.require(")")?;
            Condition::Group(Box::new(inner))
        } else if self.take("True") {
            Condition::Literal(true)
        } else if self.take("False") {
            Condition::Literal(false)
        } else if self.take("eval") {
            Condition::Eval(self.expression(true)?)
        } else if self.take("label") {
            Condition::Label(if self.at(".") {
                self.label()?
            } else {
                self.expression(false)?
            })
        } else {
            let (selector, has_target) = self.selector()?;
            if !has_target {
                return self.error("expected a test condition");
            }
            Condition::Selector(selector)
        };
        if self.take("and") {
            Ok(Condition::And(Box::new(left), Box::new(self.condition()?)))
        } else if self.take("or") {
            Ok(Condition::Or(Box::new(left), Box::new(self.condition()?)))
        } else {
            Ok(left)
        }
    }

    fn action(&mut self, kind: ActionKind) -> Result<TestStatement, Diagnostic> {
        let operand = match kind {
            ActionKind::Pause
                if self
                    .token()
                    .is_some_and(|token| matches!(self.parser.text(token), "until" | "repeat")) =>
            {
                None
            }
            ActionKind::Pause
            | ActionKind::Run
            | ActionKind::Screenshot
            | ActionKind::Keysym
            | ActionKind::Type => Some(self.expression(true)?),
            _ => None,
        };
        let clauses = match kind {
            ActionKind::Skip if self.take("fast") => vec![ActionClause::Fast],
            ActionKind::Click
            | ActionKind::Keysym
            | ActionKind::Move
            | ActionKind::Scroll
            | ActionKind::Type
            | ActionKind::Screenshot => self.action_clauses(Some(kind))?,
            _ => Vec::new(),
        };
        let wait = if kind == ActionKind::Screenshot {
            None
        } else {
            self.wait()?
        };
        Ok(TestStatement::Action {
            kind,
            operand,
            clauses,
            wait,
        })
    }

    /// The two sides of a drag use the same clauses. The caller parses 'to'.
    fn action_clauses(
        &mut self,
        kind: Option<ActionKind>,
    ) -> Result<Vec<ActionClause>, Diagnostic> {
        let mut clauses = Vec::new();
        loop {
            let clause = match kind {
                Some(ActionKind::Screenshot) if self.take("max_pixel_difference") => {
                    ActionClause::MaxPixelDifference(self.expression(true)?)
                }
                Some(ActionKind::Screenshot) if self.take("crop") => {
                    ActionClause::Crop(self.expression(true)?)
                }
                Some(ActionKind::Screenshot) => break,
                None | Some(ActionKind::Click) if self.take("button") => {
                    ActionClause::Button(self.expression(true)?)
                }
                None if self.take("steps") => ActionClause::Steps(self.expression(true)?),
                Some(ActionKind::Click) if self.take("always") => ActionClause::Always,
                Some(ActionKind::Scroll) if self.take("amount") => {
                    ActionClause::Amount(self.expression(true)?)
                }
                _ if self.take("pos") => ActionClause::Position(self.expression(true)?),
                _ => {
                    let (selector, has_target) = self.selector()?;
                    if !selector.clauses.is_empty() {
                        clauses.push(ActionClause::Selector(selector));
                    }
                    if !has_target {
                        break;
                    }
                    continue;
                }
            };
            clauses.push(clause);
        }
        Ok(clauses)
    }

    fn wait(&mut self) -> Result<Option<Wait>, Diagnostic> {
        if self.take("until") {
            let condition = self.condition()?;
            let timeout = self
                .take("timeout")
                .then(|| self.expression(true))
                .transpose()?;
            Ok(Some(Wait::Until { condition, timeout }))
        } else if self.take("repeat") {
            let count = self.expression(true)?;
            let timeout = self
                .take("timeout")
                .then(|| self.expression(true))
                .transpose()?;
            Ok(Some(Wait::Repeat { count, timeout }))
        } else {
            Ok(None)
        }
    }
}
