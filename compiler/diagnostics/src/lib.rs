//! Source coordinates and single-line diagnostics shared by the frontend.
use std::path::Path;

/// Half-open byte offsets into the original UTF-8 input.
pub type Span = std::ops::Range<usize>;

/// One-based line and Unicode scalar column.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// Index built once per file. Stores scalar boundaries for non-quadratic token dumps.
pub struct Source<'a> {
    text: &'a str,
    lines: Vec<usize>,
    chars: Vec<usize>,
}

impl<'a> Source<'a> {
    /// Index UTF-8, treating an initial BOM as invisible.
    pub fn new(text: &'a str) -> Self {
        let start = if text.starts_with('\u{feff}') { 3 } else { 0 };
        let mut lines = vec![start];
        let mut chars = Vec::new();
        for (i, c) in text.char_indices().filter(|(i, _)| *i >= start) {
            chars.push(i);
            if c == '\n' || (c == '\r' && text.as_bytes().get(i + 1) != Some(&b'\n')) {
                lines.push(i + 1);
            }
        }
        Self { text, lines, chars }
    }

    /// Convert a byte offset, clamping out-of-file offsets.
    pub fn position(&self, offset: usize) -> Position {
        let row = self
            .lines
            .partition_point(|&b| b <= offset)
            .saturating_sub(1);
        let count = |end| self.chars.partition_point(|&b| b < end);
        Position {
            line: row + 1,
            column: 1 + count(offset) - count(self.lines[row]),
        }
    }

    /// Render a diagnostic with a caret under the offending range.
    pub fn render(&self, path: &Path, d: &Diagnostic) -> String {
        let Position { line, column } = self.position(d.span.start);
        let start = self.lines[line - 1];
        let end = self.lines.get(line).copied().unwrap_or(self.text.len());
        let snippet = self.text[start..end].trim_end_matches(['\r', '\n']);
        let padding: String = snippet
            .chars()
            .take(column - 1)
            .map(|c| if c == '\t' { '\t' } else { ' ' })
            .collect();
        let width = self
            .text
            .get(d.span.clone())
            .unwrap_or_default()
            .chars()
            .take_while(|c| !matches!(c, '\n' | '\r'))
            .count()
            .max(1);
        format!(
            "error[{}]: {}\n --> {}:{line}:{column}\n{line} | {snippet}\n{:blank$} | {padding}{}\n = Подсказка: {}",
            d.code,
            d.message,
            path.display(),
            "",
            "^".repeat(width),
            d.hint,
            blank = line.to_string().len()
        )
    }
}

/// Recoverable error tied to a source range.
#[derive(Debug, serde::Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: &'static str,
    pub span: Span,
    pub hint: &'static str,
}

#[test]
fn positions() {
    let source = Source::new("\u{feff}Я\r\n🙂X\r");
    assert_eq!(source.position(3), Position { line: 1, column: 1 });
    assert_eq!(source.position(11), Position { line: 2, column: 2 });
    assert_eq!(source.position(13), Position { line: 3, column: 1 });
}
