//! Recognize registered statement names without interpreting their arguments.
use super::{Line, Parser};
use crate::Diagnostic;
use crate::custom::{Block, Registration};
use crate::syntax::StatementKind;

impl Parser<'_> {
    pub(super) fn custom_statement(
        &mut self,
        line: &Line,
    ) -> Result<Option<StatementKind>, Diagnostic> {
        let first = self.text(&line.code[0]);
        let second = line.code.get(1).map(|token| self.text(token));
        let builtin = builtin_prefix_len(first, second);

        let mut matched = None;
        let mut partial = 0;
        for registration in self.registrations {
            let words = registration.name.split_whitespace();
            let count = words.clone().count();
            let common = words
                .zip(&line.code)
                .take_while(|(word, token)| *word == self.text(token))
                .count();
            partial = partial.max(common);
            if count != 0 && common == count && matched.is_none_or(|(length, _)| count >= length) {
                matched = Some((count, registration));
            }
        }
        let custom = matched.map_or(0, |(length, _)| length);
        if partial > builtin.max(custom) {
            return self.error(line.span.start, "incomplete creator-defined statement name");
        }
        let Some((_, Registration { block, .. })) =
            matched.filter(|(length, _)| *length >= builtin)
        else {
            return Ok(None);
        };

        // Ren'Py groups a child block by indentation before invoking its callback.
        let following = &self.lines[self.index + 1..];
        let first_child = following.iter().find(|line| !line.code.is_empty());
        let has_block = first_child.is_some_and(|child| child.indent > line.indent);
        match (block, has_block) {
            (Block::Required, false) => {
                return self.error(line.span.end, "creator-defined statement expects a block");
            }
            (Block::Forbidden, true) => {
                return self.error(
                    first_child.unwrap().span.start,
                    "creator-defined statement does not accept a block",
                );
            }
            _ => {}
        }

        let start = line.physical.start;
        let mut end = line.physical.end;
        self.index += 1;
        if has_block {
            while let Some(child) = self.lines.get(self.index) {
                if child.indent <= line.indent
                    && (!child.code.is_empty()
                        || self.lines[self.index + 1..]
                            .iter()
                            .find(|candidate| !candidate.code.is_empty())
                            .is_none_or(|next| next.indent <= line.indent))
                {
                    break;
                }
                end = child.physical.end;
                self.index += 1;
            }
        }
        self.preserve_script_indent |= line.indent != 0;
        Ok(Some(StatementKind::Custom { source: start..end }))
    }
}

fn builtin_prefix_len(first: &str, second: Option<&str>) -> usize {
    match (first, second) {
        ("show" | "hide" | "call", Some("screen"))
        | ("show", Some("layer"))
        | ("init", Some("offset" | "label"))
        | ("rpy", Some("monologue" | "python"))
        | ("play" | "queue" | "stop", Some("music" | "sound"))
        | ("voice", Some("sustain"))
        | ("nvl", Some("show" | "hide" | "clear"))
        | ("window", Some("show" | "hide" | "auto")) => 2,
        _ => usize::from(matches!(
            first,
            "$" | "if"
                | "IF"
                | "while"
                | "pass"
                | "menu"
                | "return"
                | "jump"
                | "call"
                | "scene"
                | "show"
                | "camera"
                | "hide"
                | "with"
                | "image"
                | "define"
                | "default"
                | "transform"
                | "python"
                | "label"
                | "init"
                | "screen"
                | "testcase"
                | "testsuite"
                | "translate"
                | "style"
                | "play"
                | "queue"
                | "stop"
                | "voice"
                | "pause"
                | "layeredimage"
        )),
    }
}
