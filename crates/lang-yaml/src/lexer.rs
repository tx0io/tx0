//! The YAML lexer, after chapters 6 to 9 of the YAML 1.2 specification.
//!
//! One pass over the bytes. Indicators are tokens only where the specification makes them
//! indicators: `-`, `?` and `:` when a space, a line break or (in flow collections) a flow
//! indicator follows; `#` after whitespace. Plain scalars are one token per line; quoted
//! scalars may span lines. A block scalar takes its header and every following line that is
//! indented more than the node that holds it, which the lexer tracks per line: the column
//! of the last key or dash before the header.

use tx0_syntax::{Lexed, TriviaClass};

use crate::kind::*;

/// The tokens and trivia of a text, and the column of each token, which the grammar needs
/// to find block collections.
#[derive(Debug)]
pub struct Lexing {
    pub lexed: Lexed,
    pub columns: Vec<u32>,
    pub lines: Vec<u32>,
}

#[must_use]
pub fn lex(text: &[u8]) -> Lexing {
    let mut lexer = Lexer {
        text,
        pos: 0,
        out: Lexed::new(text),
        columns: Vec::new(),
        lines: Vec::new(),
        line: 0,
        line_start: 0,
        flow: 0,
        parent: -1,
        last_scalar: None,
    };
    lexer.run();
    let Lexer { out, columns, lines, .. } = lexer;
    Lexing { lexed: out, columns, lines }
}

struct Lexer<'a> {
    text: &'a [u8],
    pos: usize,
    out: Lexed,
    columns: Vec<u32>,
    lines: Vec<u32>,
    line: u32,
    line_start: usize,
    /// Depth of flow collections.
    flow: u32,
    /// The column of the node that holds what follows on this line: the last key or dash,
    /// or -1 at the start of a line.
    parent: i64,
    /// The column of the last scalar on this line, which a `:` makes a key.
    last_scalar: Option<i64>,
}

fn is_flow_indicator(b: u8) -> bool {
    matches!(b, b',' | b'[' | b']' | b'{' | b'}')
}

fn is_blank(b: Option<u8>) -> bool {
    matches!(b, None | Some(b' ' | b'\t' | b'\r' | b'\n'))
}

impl Lexer<'_> {
    fn peek(&self, ahead: usize) -> Option<u8> {
        self.text.get(self.pos + ahead).copied()
    }

    fn column(&self, at: usize) -> i64 {
        i64::try_from(at - self.line_start).unwrap_or(i64::MAX)
    }

    fn token(&mut self, kind: tx0_syntax::SyntaxKind, start: usize) {
        self.out.token(kind, start);
        self.columns.push(u32::try_from(start - self.line_start).unwrap_or(u32::MAX));
        self.lines.push(self.line);
    }

    fn newline(&mut self, at: usize) {
        self.line += 1;
        self.line_start = at + 1;
        self.parent = -1;
        self.last_scalar = None;
    }

    fn line_end(&self, from: usize) -> usize {
        self.text[from..].iter().position(|&b| b == b'\n').map_or(self.text.len(), |i| from + i)
    }

    fn run(&mut self) {
        if self.text.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
            self.line_start = 3;
        }
        loop {
            self.trivia();
            if self.pos >= self.text.len() {
                break;
            }
            self.next_token();
        }
        self.out.finish(self.text.len());
        self.columns.push(u32::try_from(self.text.len() - self.line_start.min(self.text.len())).unwrap_or(0));
        self.lines.push(self.line);
    }

    /// Spaces, line breaks and comments.
    fn trivia(&mut self) {
        while self.pos < self.text.len() {
            let start = self.pos;
            match self.text[start] {
                b' ' | b'\t' | b'\r' | b'\n' => {
                    while let Some(&b) = self.text.get(self.pos) {
                        match b {
                            b' ' | b'\t' | b'\r' => self.pos += 1,
                            b'\n' => {
                                self.newline(self.pos);
                                self.pos += 1;
                            }
                            _ => break,
                        }
                    }
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                }
                b'#' if start == 0 || matches!(self.text[start - 1], b' ' | b'\t' | b'\r' | b'\n') => {
                    self.out.trivia(COMMENT, TriviaClass::Comment, start);
                    self.pos = self.line_end(start);
                }
                _ => return,
            }
        }
    }

    // One arm per indicator reads better than a split by an arbitrary line count.
    #[allow(clippy::too_many_lines)]
    fn next_token(&mut self) {
        let start = self.pos;
        let b = self.text[start];
        let column = self.column(start);
        let after = self.peek(1);
        let at_line_start = start == self.line_start;
        // Document markers and directives at the start of a line.
        if at_line_start && self.flow == 0 {
            if (self.text[start..].starts_with(b"---") || self.text[start..].starts_with(b"..."))
                && is_blank(self.text.get(start + 3).copied())
            {
                let kind = if b == b'-' { DOC_START } else { DOC_END };
                self.token(kind, start);
                self.pos += 3;
                return;
            }
            if b == b'%' {
                self.token(DIRECTIVE, start);
                self.pos = self.line_end(start);
                return;
            }
        }
        let in_flow = self.flow > 0;
        let ends_indicator =
            |next: Option<u8>| is_blank(next) || (in_flow && next.is_some_and(is_flow_indicator));
        match b {
            b'-' if ends_indicator(after) && !in_flow => {
                self.token(DASH, start);
                self.pos += 1;
                self.parent = column;
                self.last_scalar = None;
            }
            b'?' if ends_indicator(after) => {
                self.token(QUESTION, start);
                self.pos += 1;
                self.parent = column;
            }
            b':' if ends_indicator(after)
                || (in_flow
                    && self.last_scalar.is_some()
                    && self
                        .out
                        .tokens()
                        .last()
                        .is_some_and(|t| matches!(t.kind, SINGLE_QUOTED | DOUBLE_QUOTED))) =>
            {
                self.token(COLON, start);
                self.pos += 1;
                if let Some(key) = self.last_scalar.take() {
                    self.parent = key;
                }
            }
            b',' if in_flow => {
                self.token(COMMA, start);
                self.pos += 1;
            }
            b'[' | b'{' => {
                self.token(if b == b'[' { L_BRACK } else { L_BRACE }, start);
                self.pos += 1;
                self.flow += 1;
                self.last_scalar = None;
            }
            b']' | b'}' => {
                self.token(if b == b']' { R_BRACK } else { R_BRACE }, start);
                self.pos += 1;
                self.flow = self.flow.saturating_sub(1);
                self.last_scalar = Some(column);
            }
            b'&' | b'*' | b'!' => {
                let kind = match b {
                    b'&' => ANCHOR,
                    b'*' => ALIAS,
                    _ => TAG,
                };
                let len = self.text[start..]
                    .iter()
                    .take_while(|&&c| !is_blank(Some(c)) && (!in_flow || !is_flow_indicator(c)))
                    .count()
                    .max(1);
                self.token(kind, start);
                self.pos += len;
                if kind == ALIAS {
                    self.last_scalar = Some(column);
                }
            }
            b'"' => {
                self.token(DOUBLE_QUOTED, start);
                self.double_quoted(start);
                self.last_scalar = Some(column);
            }
            b'\'' => {
                self.token(SINGLE_QUOTED, start);
                self.single_quoted(start);
                self.last_scalar = Some(column);
            }
            b'|' | b'>' if !in_flow => {
                self.token(BLOCK_SCALAR, start);
                self.block_scalar(start);
            }
            _ => {
                self.token(PLAIN, start);
                self.plain(start);
                self.last_scalar = Some(column);
            }
        }
    }

    fn plain(&mut self, start: usize) {
        let in_flow = self.flow > 0;
        let mut i = start + 1;
        let mut end = i;
        while i < self.text.len() {
            let b = self.text[i];
            match b {
                b'\n' | b'\r' => break,
                b':' => {
                    let next = self.text.get(i + 1).copied();
                    if is_blank(next) || (in_flow && next.is_some_and(is_flow_indicator)) {
                        break;
                    }
                }
                b'#' if matches!(self.text[i - 1], b' ' | b'\t') => break,
                _ if in_flow && is_flow_indicator(b) => break,
                _ => {}
            }
            i += 1;
            if !matches!(b, b' ' | b'\t') {
                end = i;
            }
        }
        self.pos = end;
    }

    fn double_quoted(&mut self, start: usize) {
        let mut i = start + 1;
        while i < self.text.len() {
            match self.text[i] {
                b'\\' => i += 2,
                b'"' => {
                    self.pos = i + 1;
                    self.count_lines(start, self.pos);
                    return;
                }
                _ => i += 1,
            }
        }
        self.unterminated(start);
    }

    fn single_quoted(&mut self, start: usize) {
        let mut i = start + 1;
        while i < self.text.len() {
            if self.text[i] == b'\'' {
                if self.text.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                self.pos = i + 1;
                self.count_lines(start, self.pos);
                return;
            }
            i += 1;
        }
        self.unterminated(start);
    }

    /// A quoted scalar without its closing quote ends with its line.
    fn unterminated(&mut self, start: usize) {
        let end = self.line_end(start);
        self.out.error(start, end, "the quoted scalar has no closing quote");
        self.pos = end;
    }

    fn count_lines(&mut self, start: usize, end: usize) {
        for i in start..end {
            if self.text[i] == b'\n' {
                self.newline(i);
            }
        }
    }

    fn block_scalar(&mut self, start: usize) {
        // The header: indicators, then an optional comment, to the end of the line.
        let mut explicit = None;
        let mut i = start + 1;
        while let Some(&b) = self.text.get(i) {
            match b {
                b'1'..=b'9' => explicit = Some(i64::from(b - b'0')),
                b'+' | b'-' => {}
                _ => break,
            }
            i += 1;
        }
        let header_end = self.line_end(i);
        let after_document_start = self.out.tokens().iter().rev().nth(1).is_some_and(|t| t.kind == DOC_START)
            && self.lines.iter().rev().nth(1) == Some(&self.line);
        let parent = if self.parent >= 0 {
            self.parent
        } else if after_document_start {
            -1
        } else {
            self.column(start) - 1
        };
        let mut end = header_end;
        if header_end < self.text.len() {
            let mut line = header_end + 1;
            let mut indent = explicit.map(|d| parent.max(0) + d);
            loop {
                if line > self.text.len() {
                    break;
                }
                let line_end = self.line_end(line);
                let spaces = self.text[line..line_end].iter().take_while(|&&b| b == b' ').count();
                let blank = self.text[line..line_end].iter().all(|&b| matches!(b, b' ' | b'\t' | b'\r'));
                let spaces = i64::try_from(spaces).unwrap_or(i64::MAX);
                if blank {
                    if line_end >= self.text.len() {
                        break;
                    }
                    line = line_end + 1;
                    continue;
                }
                let required = *indent.get_or_insert(spaces);
                if spaces < required || spaces <= parent {
                    break;
                }
                end = line_end;
                if line_end >= self.text.len() {
                    break;
                }
                line = line_end + 1;
            }
        }
        self.count_lines(start, end);
        self.pos = end;
    }
}
