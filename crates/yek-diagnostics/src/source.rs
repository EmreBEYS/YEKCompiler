//! Source text with a line index.

/// A named source text plus the offsets where each line starts.
///
/// Lines end at `\n`; a `\r` directly before it is not part of the line text. Lines and
/// columns are **1-based**; columns count Unicode scalar values, not bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    name: String,
    text: String,
    line_starts: Vec<u32>,
}

impl SourceFile {
    /// Creates a source file. `name` is shown in diagnostics (usually the path).
    ///
    /// Texts of 4 GiB or more cannot be addressed by [`Span`](crate::Span); offsets beyond
    /// `u32::MAX` are not indexed.
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> SourceFile {
        let text = text.into();
        let mut line_starts = vec![0u32];
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                match u32::try_from(i + 1) {
                    Ok(next) => line_starts.push(next),
                    Err(_) => break,
                }
            }
        }
        SourceFile {
            name: name.into(),
            text,
            line_starts,
        }
    }

    /// The name given at construction.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The full text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Number of lines. An empty text has one (empty) line; a trailing newline starts a new, empty line.
    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// Clamps `offset` to the text and moves it back to a character boundary.
    fn clamp(&self, offset: u32) -> usize {
        let mut o = (offset as usize).min(self.text.len());
        while !self.text.is_char_boundary(o) {
            o -= 1;
        }
        o
    }

    /// 0-based index of the line containing `offset` (offsets past the end map to the last line).
    fn line_index(&self, offset: u32) -> usize {
        self.line_starts
            .partition_point(|&s| s <= offset)
            .saturating_sub(1)
    }

    /// 1-based line and column of a byte offset. Out-of-range offsets are clamped to the end of the text.
    pub fn line_col(&self, offset: u32) -> (usize, usize) {
        let o = self.clamp(offset);
        let idx = self.line_index(o as u32);
        let start = self.line_starts[idx] as usize;
        (idx + 1, self.text[start..o].chars().count() + 1)
    }

    /// Byte range of the text of 1-based `line`, without the line terminator.
    pub fn line_range(&self, line: usize) -> Option<std::ops::Range<usize>> {
        let idx = line.checked_sub(1)?;
        let start = *self.line_starts.get(idx)? as usize;
        let mut end = match self.line_starts.get(idx + 1) {
            Some(&next) => next as usize - 1, // drop '\n'
            None => self.text.len(),
        };
        if end > start && self.text.as_bytes()[end - 1] == b'\r' {
            end -= 1;
        }
        Some(start..end)
    }

    /// Text of 1-based `line` without its terminator.
    pub fn line_text(&self, line: usize) -> Option<&str> {
        self.line_range(line).map(|r| &self.text[r])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_col_basic() {
        let f = SourceFile::new("a.c", "ab\ncd\n\nx");
        assert_eq!(f.line_col(0), (1, 1));
        assert_eq!(f.line_col(1), (1, 2));
        assert_eq!(f.line_col(2), (1, 3)); // the '\n' itself
        assert_eq!(f.line_col(3), (2, 1));
        assert_eq!(f.line_col(6), (3, 1));
        assert_eq!(f.line_col(7), (4, 1));
        assert_eq!(f.line_col(8), (4, 2)); // end of text
        assert_eq!(f.line_col(999), (4, 2)); // clamped
        assert_eq!(f.line_count(), 4);
    }

    #[test]
    fn columns_count_characters() {
        let f = SourceFile::new("a.c", "é=1");
        assert_eq!(f.line_col(2), (1, 2));
        assert_eq!(f.line_col(1), (1, 1)); // inside 'é': moved back to its start
    }

    #[test]
    fn line_text_strips_terminators() {
        let f = SourceFile::new("a.c", "one\r\ntwo\n\nlast");
        assert_eq!(f.line_text(1), Some("one"));
        assert_eq!(f.line_text(2), Some("two"));
        assert_eq!(f.line_text(3), Some(""));
        assert_eq!(f.line_text(4), Some("last"));
        assert_eq!(f.line_text(5), None);
        assert_eq!(f.line_text(0), None);
    }

    #[test]
    fn empty_and_trailing_newline() {
        let e = SourceFile::new("e.c", "");
        assert_eq!(e.line_count(), 1);
        assert_eq!(e.line_col(0), (1, 1));
        assert_eq!(e.line_text(1), Some(""));
        let t = SourceFile::new("t.c", "a\n");
        assert_eq!(t.line_count(), 2);
        assert_eq!(t.line_col(2), (2, 1));
    }
}
