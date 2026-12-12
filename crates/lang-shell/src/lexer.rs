//! The shell lexer, after the POSIX shell command language with the common additions of
//! bash.
//!
//! One pass over the bytes. A word runs up to an unquoted blank, line break or operator
//! character; quotes, `$( )`, `${ }`, backquotes and process substitutions `<( )` are
//! followed with a stack, not by recursion, so the time is linear and no input can exhaust
//! the stack. A word whose quote or substitution never closes runs to the end of the file.
//! Here-documents (`<<EOF`, `<<-EOF`) take the lines after their command up to their
//! delimiter.

use tx0_syntax::{Lexed, TriviaClass};

use crate::kind::*;

#[must_use]
pub fn lex(text: &[u8]) -> Lexed {
    let mut lexer = Lexer { text, pos: 0, out: Lexed::new(text), heredocs: Vec::new(), delimiter: None };
    lexer.run();
    lexer.out
}

struct Lexer<'a> {
    text: &'a [u8],
    pos: usize,
    out: Lexed,
    /// Here-documents announced on the current line, read after its line break.
    heredocs: Vec<Heredoc>,
    /// After `<<` or `<<-`: whether the delimiter word that follows strips tabs.
    delimiter: Option<bool>,
}

struct Heredoc {
    delimiter: Vec<u8>,
    strip_tabs: bool,
}

/// What a word is inside of while it is scanned.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Within {
    /// `$( )`, `<( )`, `>( )`, `$(( ))`, or `( )` of an array or pattern.
    Paren,
    DoubleQuote,
    Backquote,
    /// `${ }`
    Brace,
}

impl Lexer<'_> {
    fn run(&mut self) {
        if self.text.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        while self.pos < self.text.len() {
            self.next();
        }
        self.out.finish(self.text.len());
    }

    fn at(&self, i: usize) -> u8 {
        self.text.get(i).copied().unwrap_or(0)
    }

    fn line_end(&self, from: usize) -> usize {
        self.text[from..].iter().position(|&b| b == b'\n').map_or(self.text.len(), |i| from + i)
    }

    fn token(&mut self, kind: tx0_syntax::SyntaxKind, len: usize) {
        self.out.token(kind, self.pos);
        self.pos = (self.pos + len).min(self.text.len());
    }

    fn next(&mut self) {
        let start = self.pos;
        let b = self.at(start);
        match b {
            b' ' | b'\t' | b'\r' => {
                let n = self.text[start..].iter().take_while(|&&b| matches!(b, b' ' | b'\t' | b'\r')).count();
                self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                self.pos += n;
            }
            b'\\' if self.at(start + 1) == b'\n' => {
                self.out.trivia(CONTINUATION, TriviaClass::Whitespace, start);
                self.pos += 2;
            }
            b'\\' if self.at(start + 1) == b'\r' && self.at(start + 2) == b'\n' => {
                self.out.trivia(CONTINUATION, TriviaClass::Whitespace, start);
                self.pos += 3;
            }
            b'\n' => {
                self.delimiter = None;
                self.token(NEWLINE, 1);
                self.heredoc_bodies();
            }
            b'#' => {
                self.out.trivia(COMMENT, TriviaClass::Comment, start);
                self.pos = self.line_end(start);
            }
            b'|' => match self.at(start + 1) {
                b'|' => self.token(OR_OR, 2),
                b'&' => self.token(PIPE, 2),
                _ => self.token(PIPE, 1),
            },
            b'&' => match self.at(start + 1) {
                b'&' => self.token(AND_AND, 2),
                b'>' => self.token(REDIRECT, if self.at(start + 2) == b'>' { 3 } else { 2 }),
                _ => self.token(AMP, 1),
            },
            b';' => match (self.at(start + 1), self.at(start + 2)) {
                (b';', b'&') => self.token(CASE_END, 3),
                (b';' | b'&', _) => self.token(CASE_END, 2),
                _ => self.token(SEMI, 1),
            },
            b'(' if self.at(start + 1) == b'(' => {
                // An arithmetic command, `(( i++ ))`, is one word.
                let end = self.scan(start + 2, &mut vec![Within::Paren, Within::Paren]);
                self.token(WORD, end - start);
            }
            b'(' => self.token(L_PAREN, 1),
            b')' => self.token(R_PAREN, 1),
            b'<' | b'>' if self.at(start + 1) == b'(' => self.word(),
            b'<' | b'>' => self.redirect(start),
            b'0'..=b'9' => {
                let digits = self.text[start..].iter().take_while(|b| b.is_ascii_digit()).count();
                let after = start + digits;
                if matches!(self.at(after), b'<' | b'>') && self.at(after + 1) != b'(' {
                    self.redirect(start);
                } else {
                    self.word();
                }
            }
            _ => self.word(),
        }
    }

    /// A redirection operator, with the file descriptor before it: `>`, `2>&1`, `<<-`.
    fn redirect(&mut self, start: usize) {
        let mut i = start;
        while self.at(i).is_ascii_digit() {
            i += 1;
        }
        let op = self.at(i);
        i += 1;
        let next = self.at(i);
        let mut heredoc = None;
        if op == b'<' && next == b'<' {
            i += 1;
            if self.at(i) == b'<' {
                i += 1;
            } else if self.at(i) == b'-' {
                i += 1;
                heredoc = Some(true);
            } else {
                heredoc = Some(false);
            }
        } else if matches!(next, b'>' | b'&' | b'|') || (op == b'<' && next == b'>') {
            i += 1;
        }
        // `>&2` and `<&-` name their target in the same token.
        if self.at(i - 1) == b'&' {
            while self.at(i).is_ascii_digit() || self.at(i) == b'-' {
                i += 1;
            }
        }
        self.token(REDIRECT, i - start);
        if heredoc.is_some() {
            self.delimiter = heredoc;
        }
    }

    fn word(&mut self) {
        let start = self.pos;
        let end = self.scan(start, &mut Vec::new());
        let end = if end == start { start + 1 } else { end };
        self.token(WORD, end - start);
        if let Some(strip_tabs) = self.delimiter.take() {
            let delimiter = unquote(&self.text[start..end]);
            self.heredocs.push(Heredoc { delimiter, strip_tabs });
        }
    }

    /// The end of the word that starts at `from`, inside of what `stack` says.
    fn scan(&self, from: usize, stack: &mut Vec<Within>) -> usize {
        let text = self.text;
        let mut i = from;
        while i < text.len() {
            let b = text[i];
            let next = self.at(i + 1);
            match stack.last().copied() {
                None => match b {
                    b'<' | b'>' if next == b'(' => {
                        stack.push(Within::Paren);
                        i += 2;
                    }
                    // An array, `a=(x y)`, or an extended pattern, `@(a|b)`.
                    b'(' if i > from && matches!(text[i - 1], b'=' | b'@' | b'!' | b'+' | b'*' | b'?') => {
                        stack.push(Within::Paren);
                        i += 1;
                    }
                    b' ' | b'\t' | b'\n' | b'|' | b'&' | b';' | b'(' | b')' | b'<' | b'>' => return i,
                    b'\r' if next == b'\n' => return i,
                    _ => i = self.common(i, stack),
                },
                Some(Within::DoubleQuote) => match b {
                    b'"' => {
                        stack.pop();
                        i += 1;
                    }
                    b'\\' => i += 2,
                    b'$' | b'`' => i = self.common(i, stack),
                    _ => i += 1,
                },
                Some(Within::Backquote) => match b {
                    b'`' => {
                        stack.pop();
                        i += 1;
                    }
                    b'\\' => i += 2,
                    _ => i += 1,
                },
                Some(Within::Brace) => match b {
                    b'}' => {
                        stack.pop();
                        i += 1;
                    }
                    b'\\' => i += 2,
                    b'"' | b'$' | b'`' => i = self.common(i, stack),
                    _ => i += 1,
                },
                Some(Within::Paren) => match b {
                    b')' => {
                        stack.pop();
                        i += 1;
                    }
                    b'(' => {
                        stack.push(Within::Paren);
                        i += 1;
                    }
                    // A comment inside a command substitution.
                    b'#' if matches!(text[i - 1], b' ' | b'\t' | b'\n') => i = self.line_end(i),
                    _ => i = self.common(i, stack),
                },
            }
        }
        text.len()
    }

    /// Quotes, escapes and expansions, which every context but single quotes reads alike.
    /// Returns where to go on.
    fn common(&self, i: usize, stack: &mut Vec<Within>) -> usize {
        let next = self.at(i + 1);
        match self.text[i] {
            b'\\' => i + 2,
            b'\'' => self.single_quoted(i + 1, false),
            b'$' if next == b'\'' => self.single_quoted(i + 2, true),
            b'"' => {
                stack.push(Within::DoubleQuote);
                i + 1
            }
            b'`' => {
                stack.push(Within::Backquote);
                i + 1
            }
            b'$' if next == b'(' => {
                stack.push(Within::Paren);
                i + 2
            }
            b'$' if next == b'{' => {
                stack.push(Within::Brace);
                i + 2
            }
            _ => i + 1,
        }
    }

    /// The end of a single-quoted string whose text starts at `from`; `$'...'` strings
    /// have escapes.
    fn single_quoted(&self, from: usize, escapes: bool) -> usize {
        let mut i = from;
        while i < self.text.len() {
            match self.text[i] {
                b'\'' => return i + 1,
                b'\\' if escapes => i += 2,
                _ => i += 1,
            }
        }
        self.text.len()
    }

    /// The bodies of the here-documents announced on the line that just ended.
    fn heredoc_bodies(&mut self) {
        for heredoc in std::mem::take(&mut self.heredocs) {
            if self.pos >= self.text.len() {
                return;
            }
            let start = self.pos;
            let mut line = start;
            let mut end = self.text.len();
            while line < self.text.len() {
                let line_end = self.line_end(line);
                let mut content = &self.text[line..line_end];
                if heredoc.strip_tabs {
                    let tabs = content.iter().take_while(|&&b| b == b'\t').count();
                    content = &content[tabs..];
                }
                let content = content.strip_suffix(b"\r").unwrap_or(content);
                if content == heredoc.delimiter.as_slice() {
                    end = line_end;
                    break;
                }
                line = line_end + 1;
            }
            if end > start {
                self.out.token(HEREDOC_BODY, start);
                self.pos = end;
            }
            // The line break after the delimiter.
            if self.at(self.pos) == b'\n' && self.pos < self.text.len() {
                self.out.token(NEWLINE, self.pos);
                self.pos += 1;
            }
        }
    }
}

/// A word without its quotes and backslashes, as a here-document delimiter compares.
fn unquote(word: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(word.len());
    let mut quote = None;
    let mut i = 0;
    while i < word.len() {
        let b = word[i];
        match (quote, b) {
            (None, b'"' | b'\'') => quote = Some(b),
            (Some(q), _) if b == q => quote = None,
            (q, b'\\') if q != Some(b'\'') && i + 1 < word.len() => {
                i += 1;
                out.push(word[i]);
            }
            _ => out.push(b),
        }
        i += 1;
    }
    out
}
