//! The CSS lexer, after the tokenization of CSS Syntax Level 3, with the additions of SCSS
//! and Less in their dialects.
//!
//! One pass over the bytes. Every byte ends up in a token or a trivia piece; an
//! unterminated string or comment keeps its extent and gets an error. Numbers take their
//! unit or percent sign, and `url(` with an unquoted address is one token, as the
//! specification reads them.

use tx0_syntax::{Lexed, SyntaxKind, TriviaClass};

/// How far back from a `//` the lexer looks for the `url(` it may stand in.
const URL_LOOKBACK: usize = 4096;

use crate::Dialect;
use crate::kind::*;

#[must_use]
pub fn lex(text: &[u8], dialect: Dialect) -> Lexed {
    let mut lexer = Lexer { text, pos: 0, dialect, out: Lexed::new(text) };
    lexer.run();
    lexer.out
}

struct Lexer<'a> {
    text: &'a [u8],
    pos: usize,
    dialect: Dialect,
    out: Lexed,
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c')
}

fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80
}

fn is_name(byte: u8) -> bool {
    is_name_start(byte) || byte.is_ascii_digit() || byte == b'-'
}

impl Lexer<'_> {
    fn run(&mut self) {
        if self.text.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        loop {
            self.trivia();
            if self.pos >= self.text.len() {
                break;
            }
            let start = self.pos;
            let kind = self.token();
            self.out.token(kind, start);
        }
        self.out.finish(self.text.len());
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.text.get(self.pos + ahead).copied().unwrap_or(0)
    }

    fn line_comments(&self) -> bool {
        self.dialect != Dialect::CSS
    }

    fn trivia(&mut self) {
        while self.pos < self.text.len() {
            let start = self.pos;
            let byte = self.text[start];
            if is_space(byte) {
                while self.pos < self.text.len() && is_space(self.text[self.pos]) {
                    self.pos += 1;
                }
                self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
            } else if byte == b'/' && self.peek(1) == b'*' {
                if let Some(at) = self.text[start + 2..].windows(2).position(|w| w == b"*/") {
                    self.pos = start + 2 + at + 2;
                } else {
                    self.out.error(start, self.text.len(), "the comment is not closed with `*/`");
                    self.pos = self.text.len();
                }
                self.out.trivia(COMMENT, TriviaClass::Comment, start);
            } else if byte == b'/' && self.peek(1) == b'/' && self.line_comments() && !self.after_url_scheme()
            {
                let end = self.text[start..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .map_or(self.text.len(), |e| start + e);
                self.pos = end;
                self.out.trivia(LINE_COMMENT, TriviaClass::Comment, start);
            } else {
                break;
            }
        }
    }

    /// Whether `//` follows a scheme such as `http:`, in an unquoted address of SCSS or
    /// Less, where it does not start a comment.
    fn after_url_scheme(&self) -> bool {
        self.pos > 0
            && self.text[self.pos - 1] == b':'
            && self.text.get(self.pos.wrapping_sub(2)).is_some_and(u8::is_ascii_alphabetic)
            && {
                // The line before, as far back as an address goes: a long line of addresses
                // is not searched from its start for each one.
                let from = self.pos.saturating_sub(URL_LOOKBACK);
                let line_start = self.text[from..self.pos]
                    .iter()
                    .rposition(|&b| b == b'\n')
                    .map_or(from, |p| from + p + 1);
                let before = &self.text[line_start..self.pos];
                before.ends_with(b"http:")
                    || before.ends_with(b"https:")
                    || before.windows(4).any(|w| w.eq_ignore_ascii_case(b"url("))
            }
    }

    /// Whether an identifier starts at `at`: a name start, an escape, or `-` before one of
    /// those or before another `-`.
    fn ident_at(&self, at: usize) -> bool {
        let byte = |i: usize| self.text.get(i).copied().unwrap_or(0);
        match byte(at) {
            b'-' => {
                is_name_start(byte(at + 1))
                    || byte(at + 1) == b'-'
                    || (byte(at + 1) == b'\\' && byte(at + 2) != b'\n')
            }
            b'\\' => byte(at + 1) != b'\n' && at + 1 < self.text.len(),
            b => is_name_start(b),
        }
    }

    /// Consumes the rest of a name, with escapes, from the current position.
    fn name(&mut self) {
        while self.pos < self.text.len() {
            let byte = self.text[self.pos];
            if is_name(byte) {
                self.pos += 1;
            } else if byte == b'\\' && self.pos + 1 < self.text.len() && self.text[self.pos + 1] != b'\n' {
                self.pos += 2;
                // A hexadecimal escape takes up to six digits and one space after them.
                let mut digits = 1;
                while digits < 6 && self.pos < self.text.len() && self.text[self.pos].is_ascii_hexdigit() {
                    self.pos += 1;
                    digits += 1;
                }
                if self.pos < self.text.len()
                    && is_space(self.text[self.pos])
                    && self.text[self.pos - 1].is_ascii_hexdigit()
                {
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
    }

    fn number_at(&self, at: usize) -> bool {
        let byte = |i: usize| self.text.get(i).copied().unwrap_or(0);
        match byte(at) {
            b'0'..=b'9' => true,
            b'.' => byte(at + 1).is_ascii_digit(),
            b'+' | b'-' => {
                byte(at + 1).is_ascii_digit() || (byte(at + 1) == b'.' && byte(at + 2).is_ascii_digit())
            }
            _ => false,
        }
    }

    fn number(&mut self) -> SyntaxKind {
        if matches!(self.peek(0), b'+' | b'-') {
            self.pos += 1;
        }
        while self.peek(0).is_ascii_digit() {
            self.pos += 1;
        }
        if self.peek(0) == b'.' && self.peek(1).is_ascii_digit() {
            self.pos += 1;
            while self.peek(0).is_ascii_digit() {
                self.pos += 1;
            }
        }
        if matches!(self.peek(0), b'e' | b'E')
            && (self.peek(1).is_ascii_digit()
                || matches!(self.peek(1), b'+' | b'-') && self.peek(2).is_ascii_digit())
        {
            self.pos += 2;
            while self.peek(0).is_ascii_digit() {
                self.pos += 1;
            }
        }
        if self.peek(0) == b'%' {
            self.pos += 1;
            PERCENTAGE
        } else if self.ident_at(self.pos) {
            self.name();
            DIMENSION
        } else {
            NUMBER
        }
    }

    fn string(&mut self, quote: u8) -> SyntaxKind {
        let start = self.pos;
        self.pos += 1;
        while self.pos < self.text.len() {
            match self.text[self.pos] {
                b if b == quote => {
                    self.pos += 1;
                    return STRING;
                }
                b'\\' => self.pos += 2,
                b'\n' => break,
                _ => self.pos += 1,
            }
        }
        self.pos = self.pos.min(self.text.len());
        self.out.error(start, self.pos, "the string is not closed");
        STRING
    }

    /// An unquoted address after `url(`, up to and including `)`.
    fn url(&mut self) -> SyntaxKind {
        let start = self.pos;
        while self.pos < self.text.len() {
            match self.text[self.pos] {
                b')' => {
                    self.pos += 1;
                    return URL;
                }
                b'\\' => self.pos += 2,
                b'\n' if self.dialect == Dialect::CSS => break,
                _ => self.pos += 1,
            }
        }
        self.pos = self.pos.min(self.text.len());
        self.out.error(start, self.pos, "the address is not closed with `)`");
        URL
    }

    fn token(&mut self) -> SyntaxKind {
        let byte = self.text[self.pos];
        if self.number_at(self.pos) {
            return self.number();
        }
        if (byte == b'u' || byte == b'U')
            && self.peek(1) == b'+'
            && (self.peek(2).is_ascii_hexdigit() || self.peek(2) == b'?')
        {
            self.pos += 2;
            while self.peek(0).is_ascii_hexdigit() || matches!(self.peek(0), b'?' | b'-') {
                self.pos += 1;
            }
            return UNICODE_RANGE;
        }
        if self.ident_at(self.pos) {
            let start = self.pos;
            self.name();
            let word = &self.text[start..self.pos];
            if word.eq_ignore_ascii_case(b"url") && self.peek(0) == b'(' {
                let mut after = self.pos + 1;
                while after < self.text.len() && is_space(self.text[after]) {
                    after += 1;
                }
                let next = self.text.get(after).copied().unwrap_or(0);
                if next != b'"'
                    && next != b'\''
                    && !(self.dialect != Dialect::CSS && matches!(next, b'$' | b'@' | b'#'))
                {
                    self.pos += 1;
                    return self.url();
                }
            }
            return IDENT;
        }
        self.pos += 1;
        match byte {
            b'"' | b'\'' => {
                self.pos -= 1;
                self.string(byte)
            }
            b'@' if self.ident_at(self.pos) => {
                self.name();
                AT_KEYWORD
            }
            b'@' if self.peek(0) == b'{' && self.dialect == Dialect::LESS => {
                self.pos += 1;
                INTERP_START
            }
            b'#' if self.peek(0) == b'{' && self.dialect == Dialect::SCSS => {
                self.pos += 1;
                INTERP_START
            }
            b'#' if is_name(self.peek(0)) || self.peek(0) == b'\\' => {
                self.name();
                HASH
            }
            b'$' if self.dialect == Dialect::SCSS && self.ident_at(self.pos) => {
                self.name();
                VARIABLE
            }
            b'<' if self.text[self.pos..].starts_with(b"!--") => {
                self.pos += 3;
                CDO
            }
            b'-' if self.text[self.pos..].starts_with(b"->") => {
                self.pos += 2;
                CDC
            }
            b'{' => L_BRACE,
            b'}' => R_BRACE,
            b'(' => L_PAREN,
            b')' => R_PAREN,
            b'[' => L_BRACK,
            b']' => R_BRACK,
            b';' => SEMICOLON,
            b':' => COLON,
            b',' => COMMA,
            b'.' => DOT,
            b'>' => GT,
            b'<' => LT,
            b'+' => PLUS,
            b'-' => MINUS,
            b'~' => TILDE,
            b'*' => STAR,
            b'/' => SLASH,
            b'=' => EQ,
            b'!' => BANG,
            b'|' => PIPE,
            b'^' => CARET,
            b'$' => DOLLAR,
            b'&' => AMP,
            b'%' => PERCENT,
            b'?' => QUESTION,
            b'#' => HASH_SIGN,
            b'@' => AT_SIGN,
            b'\\' => BACKSLASH,
            // A byte that starts no token, such as a control character or a backquote.
            _ => SyntaxKind::UNKNOWN,
        }
    }
}
