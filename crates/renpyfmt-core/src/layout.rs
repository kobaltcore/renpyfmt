/// Resolves the MVP's fixed layout: four-space indentation and explicit blank lines.
///
/// Text is opaque. In particular, physical newlines and whitespace inside a
/// literal or embedded Python expression must not be reindented or trimmed.
#[derive(Default)]
pub(crate) struct Layout {
    output: String,
    pub(crate) preserve_script_indent: bool,
}

impl Layout {
    pub(crate) fn raw(&mut self, text: &str) {
        self.output.push_str(text);
    }
    pub(crate) fn line(&mut self, indent: usize, text: &str) {
        self.output.extend(std::iter::repeat_n(' ', indent));
        self.output.push_str(text);
        self.output.push('\n');
    }

    pub(crate) fn blank_line(&mut self) {
        if self.output.ends_with('\r') {
            if !self.output.ends_with("\r\r") {
                self.output.push('\r');
            }
        } else if !self.output.is_empty() && !self.output.ends_with("\n\n") {
            self.output.push('\n');
        }
    }

    pub(crate) fn finish(self) -> String {
        self.output
    }
}
