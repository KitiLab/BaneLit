use std::fmt;

/// Structured diagnostic for unsupported or invalid input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub reason: String,
    pub suggested_fix: String,
}

impl Diagnostic {
    pub fn new(
        file: impl Into<String>,
        line: usize,
        col: usize,
        reason: impl Into<String>,
        suggested_fix: impl Into<String>,
    ) -> Self {
        Self {
            file: file.into(),
            line,
            col,
            reason: reason.into(),
            suggested_fix: suggested_fix.into(),
        }
    }

    /// Format diagnostic with source line context and caret indicator.
    pub fn format_with_source(&self, src: &str) -> String {
        let mut out = format!("{}\n", self);
        if self.line > 0
            && let Some(line_text) = src.lines().nth(self.line - 1)
        {
            let col_pad = " ".repeat(self.col.saturating_sub(1));
            out.push_str(&format!(
                "  |\n{:>3} | {line_text}\n  | {col_pad}^\n",
                self.line
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_with_source_shows_caret_and_fix() {
        let d = Diagnostic::new("app.html", 2, 3, "unsupported tag <marquee>", "use <div>");
        let rendered = d.format_with_source("<html>\n  <marquee>hi</marquee>\n</html>");
        assert!(rendered.contains("2 |   <marquee>hi</marquee>"));
        assert!(rendered.contains("  |   ^"));
        assert!(rendered.contains("fix: use <div>"));
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}: error: {} (fix: {})",
            self.file, self.line, self.col, self.reason, self.suggested_fix
        )
    }
}

impl std::error::Error for Diagnostic {}

pub type Result<T> = std::result::Result<T, Diagnostic>;
