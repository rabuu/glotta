use std::fmt;

pub struct Printer {
    buffer: String,
    indent_width: usize,
    indent: usize,
    at_line_start: bool,
}

impl Printer {
    pub fn new(indent_width: usize) -> Self {
        Self {
            buffer: String::new(),
            indent_width,
            indent: 0,
            at_line_start: true,
        }
    }

    pub fn indent(&mut self) {
        self.indent = self.indent.saturating_add(1);
    }

    pub fn dedent(&mut self) {
        self.indent = self.indent.saturating_sub(1);
    }

    pub fn indented<F, O>(&mut self, f: F) -> O
    where
        F: FnOnce(&mut Self) -> O,
    {
        self.indent();
        let result = f(self);
        self.dedent();
        result
    }

    pub fn newline(&mut self) {
        self.buffer.push('\n');
        self.at_line_start = true;
    }

    pub fn to_next_line_start(&mut self) {
        if !self.at_line_start {
            self.newline();
        }
    }

    pub fn content(&self) -> &str {
        &self.buffer
    }

    pub fn finish(self) -> String {
        self.buffer
    }

    fn write_current_indent(&mut self) {
        let width = self.indent * self.indent_width;
        self.buffer.extend(std::iter::repeat_n(' ', width));
    }
}

impl fmt::Write for Printer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for (i, line) in s.split('\n').enumerate() {
            if i > 0 {
                self.newline();
            }

            if !line.is_empty() {
                if self.at_line_start {
                    self.write_current_indent();
                    self.at_line_start = false;
                }
                self.buffer.push_str(line);
            }
        }

        Ok(())
    }
}
