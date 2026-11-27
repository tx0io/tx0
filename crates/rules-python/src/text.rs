//! The lines and comments of a file, found once for the rules that measure lines or read
//! comments.

use tx0_rule::Context;
use tx0_syntax::{SyntaxTree, TokenId, TriviaClass};

/// Where the lines of a file start, which of them hold code, and the comments of the file.
#[derive(Debug, Default)]
pub(crate) struct Lines {
    /// The offset where each line starts, and the length of the text at the end.
    starts: Vec<u32>,
    /// For each line, how many lines before it hold code: the start of a token that is not
    /// empty. One more entry than there are lines.
    code_before: Vec<u32>,
    comments: Vec<Comment>,
}

/// A comment of the file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Comment {
    pub(crate) start: u32,
    pub(crate) end: u32,
    /// The token the comment stands before.
    pub(crate) token: TokenId,
    /// Whether nothing but whitespace stands before the comment on its line.
    pub(crate) own_line: bool,
}

impl Lines {
    /// The lines of the file a rule is checking.
    pub(crate) fn of(cx: &Context<'_>) -> std::rc::Rc<Self> {
        let text = cx.text().as_bytes();
        cx.shared(|tree| Self::new(text, tree))
    }

    fn new(text: &[u8], tree: &SyntaxTree) -> Self {
        let mut starts = vec![0];
        starts.extend(
            text.iter()
                .enumerate()
                .filter(|(_, b)| **b == b'\n')
                .map(|(at, _)| u32::try_from(at + 1).unwrap_or(u32::MAX)),
        );
        let len = u32::try_from(text.len()).unwrap_or(u32::MAX);
        if starts.last() == Some(&len) && len > 0 {
            starts.pop();
        }
        let lines = starts.len();
        let mut code = vec![false; lines];
        let mut comments = Vec::new();
        let mut line = 0;
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        for at in 0..count {
            let token = tree.token(TokenId(at));
            for piece in token.leading_trivia() {
                if piece.class() != TriviaClass::Comment {
                    continue;
                }
                let range = piece.text_range();
                let line_start = starts[line_index(&starts, range.start)] as usize;
                let before = text.get(line_start..range.start as usize).unwrap_or(b"");
                let own_line = before.iter().all(|b| *b == b' ' || *b == b'\t' || *b == b'\x0c');
                comments.push(Comment { start: range.start, end: range.end, token: TokenId(at), own_line });
            }
            if token.text().is_empty() {
                continue;
            }
            let start = token.text_range().start;
            while line + 1 < lines && starts[line + 1] <= start {
                line += 1;
            }
            code[line] = true;
        }
        let mut code_before = Vec::with_capacity(lines + 1);
        let mut total = 0;
        code_before.push(0);
        for has in code {
            total += u32::from(has);
            code_before.push(total);
        }
        starts.push(len);
        Self { starts, code_before, comments }
    }

    /// The number of lines.
    pub(crate) fn count(&self) -> usize {
        self.starts.len() - 1
    }

    /// The start and end of a line, without its line break.
    pub(crate) fn line(&self, text: &str, line: usize) -> (usize, usize) {
        let start = self.starts[line] as usize;
        let mut end = self.starts[line + 1] as usize;
        let bytes = text.as_bytes();
        while end > start && matches!(bytes[end - 1], b'\n' | b'\r') {
            end -= 1;
        }
        (start, end)
    }

    /// The line that holds an offset.
    pub(crate) fn line_of(&self, offset: u32) -> usize {
        line_index(&self.starts[..self.starts.len() - 1], offset)
    }

    /// The number of lines that hold code, from the line of `start` to the line of `end`.
    pub(crate) fn code_lines(&self, start: u32, end: u32) -> usize {
        let first = self.line_of(start);
        let last = self.line_of(end.saturating_sub(1).max(start));
        (self.code_before[last + 1] - self.code_before[first]) as usize
    }

    /// The number of lines from `from` up to, not including, `to` that hold code.
    pub(crate) fn code_in(&self, from: usize, to: usize) -> u32 {
        if from >= to {
            return 0;
        }
        self.code_before[to] - self.code_before[from]
    }

    /// The comments of the file, in text order.
    pub(crate) fn comments(&self) -> &[Comment] {
        &self.comments
    }
}

/// The index of the last start at or before `offset`.
fn line_index(starts: &[u32], offset: u32) -> usize {
    starts.partition_point(|s| *s <= offset).saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::Lines;

    #[test]
    fn lines_and_comments() {
        let text = "x = 1\n\n# note\ndef f():  # trailing\n    '''a\n    b'''\n";
        let tree = tx0_python::parse(text.as_bytes());
        let lines = Lines::new(text.as_bytes(), &tree);
        assert_eq!(lines.count(), 6);
        assert_eq!(lines.code_lines(0, u32::try_from(text.len()).unwrap()), 3);
        assert_eq!([lines.code_in(0, 1), lines.code_in(1, 3), lines.code_in(5, 6)], [1, 0, 0]);
        let own: Vec<bool> = lines.comments().iter().map(|c| c.own_line).collect();
        assert_eq!(own, [true, false]);
        assert_eq!(lines.line(text, 2), (7, 13));
    }
}
