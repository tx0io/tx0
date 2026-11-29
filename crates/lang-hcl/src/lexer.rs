//! The HCL lexer, after the lexical part of the HCL native syntax specification.
//!
//! One pass over the bytes. Line breaks are tokens; comments (`#`, `//` and `/* */`) are
//! trivia. A quoted template is one token, interpolations and directives included: inside
//! `${ }` and `%{ }`, braces are counted and nested strings skipped. A heredoc takes the
//! lines after its marker up to the line that holds only its delimiter.

use tx0_syntax::{Lexed, SyntaxKind, TriviaClass};

use crate::kind::*;

#[must_use]
pub fn lex(text: &[u8]) -> Lexed {
    let mut lexer = Lexer { text, pos: 0, out: Lexed::new(text) };
    lexer.run();
    lexer.out
}

struct Lexer<'a> {
    text: &'a [u8],
    pos: usize,
    out: Lexed,
}

/// Interpolations nest at most this deep; deeper text is taken as it is.
const MAX_DEPTH: u32 = 64;

impl Lexer<'_> {
    fn run(&mut self) {
        if self.text.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        while self.pos < self.text.len() {
            let start = self.pos;
            let b = self.text[start];
            match b {
                b' ' | b'\t' | b'\r' => {
                    self.pos +=
                        self.text[start..].iter().take_while(|&&c| matches!(c, b' ' | b'\t' | b'\r')).count();
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                }
                b'\n' => {
                    self.out.token(NEWLINE, start);
                    self.pos += 1;
                }
                b'#' => self.line_comment(start),
                b'/' if self.peek(1) == Some(b'/') => self.line_comment(start),
                b'/' if self.peek(1) == Some(b'*') => {
                    let end = find(self.text, start + 2, b"*/").map_or(self.text.len(), |e| e + 2);
                    if end == self.text.len() && !self.text.ends_with(b"*/") {
                        self.out.error(start, end, "the comment has no end");
                    }
                    self.out.trivia(COMMENT, TriviaClass::Comment, start);
                    self.pos = end;
                }
                _ => {
                    let kind = self.token(start);
                    self.out.token(kind, start);
                }
            }
        }
        self.out.finish(self.text.len());
    }

    fn peek(&self, ahead: usize) -> Option<u8> {
        self.text.get(self.pos + ahead).copied()
    }

    fn line_comment(&mut self, start: usize) {
        let end = self.text[start..].iter().position(|&c| c == b'\n').map_or(self.text.len(), |i| start + i);
        self.out.trivia(COMMENT, TriviaClass::Comment, start);
        self.pos = end;
    }

    fn token(&mut self, start: usize) -> SyntaxKind {
        let b = self.text[start];
        let two = self.text.get(start..start + 2).unwrap_or(b"");
        let (kind, len) = match b {
            // Letters beyond ASCII start names too, as Unicode identifiers do.
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | 0xC0..=0xFF => {
                let len = self.text[start..]
                    .iter()
                    .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | 0x80..=0xFF))
                    .count();
                (IDENT, len)
            }
            b'0'..=b'9' => (NUMBER, self.number(start)),
            b'"' => (STRING, self.string(start, 0) - start),
            b'<' if two == b"<<" && self.heredoc_marker(start).is_some() => {
                (HEREDOC, self.heredoc(start) - start)
            }
            b'{' => (L_BRACE, 1),
            b'}' => (R_BRACE, 1),
            b'[' => (L_BRACK, 1),
            b']' => (R_BRACK, 1),
            b'(' => (L_PAREN, 1),
            b')' => (R_PAREN, 1),
            b',' => (COMMA, 1),
            b'.' if self.text[start..].starts_with(b"...") => (ELLIPSIS, 3),
            b'.' => (DOT, 1),
            b'=' if two == b"==" => (EQ2, 2),
            b'=' if two == b"=>" => (ARROW, 2),
            b'=' => (EQ, 1),
            b'!' if two == b"!=" => (NEQ, 2),
            b'!' => (BANG, 1),
            b'<' if two == b"<=" => (LTE, 2),
            b'<' => (LT, 1),
            b'>' if two == b">=" => (GTE, 2),
            b'>' => (GT, 1),
            b'&' if two == b"&&" => (AND, 2),
            b'|' if two == b"||" => (OR, 2),
            b':' => (COLON, 1),
            b'?' => (QUESTION, 1),
            b'+' => (PLUS, 1),
            b'-' => (MINUS, 1),
            b'*' => (STAR, 1),
            b'/' => (SLASH, 1),
            b'%' => (PERCENT, 1),
            _ => {
                // One character, whole: continuation bytes of UTF-8 go with their lead byte.
                let len =
                    1 + self.text[start + 1..].iter().take_while(|&&c| (0x80..0xC0).contains(&c)).count();
                (SyntaxKind::UNKNOWN, len)
            }
        };
        self.pos = start + len.max(1);
        kind
    }

    fn number(&self, start: usize) -> usize {
        let mut i = start;
        let digits = |i: &mut usize| {
            while self.text.get(*i).is_some_and(u8::is_ascii_digit) {
                *i += 1;
            }
        };
        digits(&mut i);
        if self.text.get(i) == Some(&b'.') && self.text.get(i + 1).is_some_and(u8::is_ascii_digit) {
            i += 1;
            digits(&mut i);
        }
        if matches!(self.text.get(i), Some(b'e' | b'E')) {
            let mut j = i + 1;
            if matches!(self.text.get(j), Some(b'+' | b'-')) {
                j += 1;
            }
            if self.text.get(j).is_some_and(u8::is_ascii_digit) {
                i = j;
                digits(&mut i);
            }
        }
        i - start
    }

    /// The end of the quoted template starting at `start`. A template without its closing
    /// quote ends before the line break.
    fn string(&mut self, start: usize, depth: u32) -> usize {
        let mut i = start + 1;
        while i < self.text.len() {
            match self.text[i] {
                b'\\' => i += 2,
                b'"' => return i + 1,
                b'\n' => break,
                b'$' | b'%' if self.text.get(i + 1) == Some(&b'{') => {
                    if self.text.get(i.wrapping_sub(1)) == Some(&self.text[i]) && i > start + 1 {
                        // `$${` and `%%{` are escapes.
                        i += 2;
                        continue;
                    }
                    i = self.interpolation(i + 2, depth);
                }
                _ => i += 1,
            }
        }
        let end = i.min(self.text.len());
        self.out.error(start, end, "the string has no closing quote");
        end
    }

    /// The end of an interpolation whose body starts at `from`, just after its `}`.
    fn interpolation(&mut self, from: usize, depth: u32) -> usize {
        let mut i = from;
        let mut braces = 1u32;
        while i < self.text.len() {
            match self.text[i] {
                b'{' => braces += 1,
                b'}' => {
                    braces -= 1;
                    if braces == 0 {
                        return i + 1;
                    }
                }
                b'"' if depth < MAX_DEPTH => {
                    i = self.string(i, depth + 1);
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
        self.text.len()
    }

    /// The delimiter of a heredoc marker at `start`, and whether it is indented (`<<-`).
    fn heredoc_marker(&self, start: usize) -> Option<(Vec<u8>, usize)> {
        let mut i = start + 2;
        if self.text.get(i) == Some(&b'-') {
            i += 1;
        }
        let name = self.text[i..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count();
        if name == 0 || !self.text[i].is_ascii_alphabetic() {
            return None;
        }
        // Only blanks may follow the name on its line; the first other byte decides, so the
        // rest of a long line is not searched for its end.
        let rest = &self.text[i + name..];
        let line = rest.iter().position(|c| !matches!(c, b' ' | b'\t' | b'\r'))?;
        (rest[line] == b'\n').then(|| (self.text[i..i + name].to_vec(), i + name + line))
    }

    fn heredoc(&mut self, start: usize) -> usize {
        let (delimiter, header_end) = self.heredoc_marker(start).expect("checked by the caller");
        let mut line = header_end + 1;
        while line < self.text.len() {
            let end =
                self.text[line..].iter().position(|&c| c == b'\n').map_or(self.text.len(), |i| line + i);
            if self.text[line..end].trim_ascii() == delimiter.as_slice() {
                return end;
            }
            line = end + 1;
        }
        self.out.error(start, self.text.len(), "the heredoc has no end");
        self.text.len()
    }
}

fn find(text: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    text.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|p| p + from)
}
