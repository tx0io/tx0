//! The Go lexer, after "Lexical elements" in the Go specification.
//!
//! One pass over the bytes. Every byte ends up in a token or a trivia piece; malformed
//! literals keep their extent and get an error, and bytes that start no token become
//! `UNKNOWN` tokens. Semicolons are inserted as in the specification: when a line ends
//! after an identifier, a literal, one of the keywords `break`, `continue`,
//! `fallthrough` and `return`, or one of `++`, `--`, `)`, `]` and `}`. The inserted
//! semicolon is an empty token right after that token, so the newline and any comment
//! before it lead the next token.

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

impl Lexer<'_> {
    fn run(&mut self) {
        if self.text.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        // End of the last token if a newline after it would insert a semicolon.
        let mut semicolon_after = None;
        loop {
            let newline = self.trivia();
            if let Some(end) = semicolon_after
                && (newline || self.pos == self.text.len())
            {
                self.out.insert(SEMICOLON, end);
            }
            if self.pos == self.text.len() {
                break;
            }
            let start = self.pos;
            let kind = self.token();
            self.out.token(kind, start);
            semicolon_after = ends_line(kind).then_some(self.pos);
        }
        self.out.finish(self.text.len());
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.text.get(self.pos + ahead).copied().unwrap_or(0)
    }

    fn at_end(&self) -> bool {
        self.pos >= self.text.len()
    }

    fn error(&mut self, start: usize, end: usize, message: impl Into<String>) {
        self.out.error(start, end, message);
    }

    /// Lexes trivia up to the next token and reports whether it contains a line break.
    fn trivia(&mut self) -> bool {
        let mut newline = false;
        while let Some(&byte) = self.text.get(self.pos) {
            let start = self.pos;
            match byte {
                b' ' | b'\t' | b'\r' | b'\n' => {
                    let rest = &self.text[start..];
                    let len = rest
                        .iter()
                        .position(|&b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
                        .unwrap_or(rest.len());
                    newline |= rest[..len].contains(&b'\n');
                    self.pos += len;
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                }
                b'/' if self.peek(1) == b'/' => {
                    self.pos = memchr(b'\n', self.text, self.pos).unwrap_or(self.text.len());
                    self.check_text(start, self.pos);
                    self.out.trivia(LINE_COMMENT, comment_class(&self.text[start..self.pos]), start);
                }
                b'/' if self.peek(1) == b'*' => {
                    if let Some(end) = comment_end(self.text, start + 2) {
                        self.pos = end + 2;
                    } else {
                        self.pos = self.text.len();
                        self.error(start, self.pos, "comment not terminated");
                    }
                    let comment = &self.text[start..self.pos];
                    newline |= comment.contains(&b'\n');
                    self.check_text(start, self.pos);
                    self.out.trivia(BLOCK_COMMENT, comment_class(comment), start);
                }
                _ => break,
            }
        }
        newline
    }

    fn token(&mut self) -> SyntaxKind {
        let start = self.pos;
        let byte = self.text[start];
        self.pos += 1;
        let next = self.peek(0);
        let (kind, len) = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => return self.identifier(start),
            b'0'..=b'9' => return self.number(start),
            b'.' if next.is_ascii_digit() => return self.number(start),
            b'"' => return self.string(start),
            b'`' => return self.raw_string(start),
            b'\'' => return self.rune(start),
            0x80.. => return self.non_ascii(start),
            b'.' if next == b'.' && self.peek(1) == b'.' => (ELLIPSIS, 3),
            b'.' => (DOT, 1),
            b'(' => (L_PAREN, 1),
            b')' => (R_PAREN, 1),
            b'[' => (L_BRACK, 1),
            b']' => (R_BRACK, 1),
            b'{' => (L_BRACE, 1),
            b'}' => (R_BRACE, 1),
            b',' => (COMMA, 1),
            b';' => (SEMICOLON, 1),
            b'~' => (TILDE, 1),
            b':' if next == b'=' => (COLON_EQ, 2),
            b':' => (COLON, 1),
            b'+' if next == b'+' => (PLUS_PLUS, 2),
            b'+' if next == b'=' => (PLUS_EQ, 2),
            b'+' => (PLUS, 1),
            b'-' if next == b'-' => (MINUS_MINUS, 2),
            b'-' if next == b'=' => (MINUS_EQ, 2),
            b'-' => (MINUS, 1),
            b'*' if next == b'=' => (STAR_EQ, 2),
            b'*' => (STAR, 1),
            b'/' if next == b'=' => (SLASH_EQ, 2),
            b'/' => (SLASH, 1),
            b'%' if next == b'=' => (PERCENT_EQ, 2),
            b'%' => (PERCENT, 1),
            b'^' if next == b'=' => (CARET_EQ, 2),
            b'^' => (CARET, 1),
            b'<' if next == b'<' && self.peek(1) == b'=' => (SHL_EQ, 3),
            b'<' if next == b'<' => (SHL, 2),
            b'<' if next == b'=' => (LT_EQ, 2),
            b'<' if next == b'-' => (ARROW, 2),
            b'<' => (LT, 1),
            b'>' if next == b'>' && self.peek(1) == b'=' => (SHR_EQ, 3),
            b'>' if next == b'>' => (SHR, 2),
            b'>' if next == b'=' => (GT_EQ, 2),
            b'>' => (GT, 1),
            b'=' if next == b'=' => (EQ_EQ, 2),
            b'=' => (EQ, 1),
            b'!' if next == b'=' => (BANG_EQ, 2),
            b'!' => (BANG, 1),
            b'&' if next == b'^' && self.peek(1) == b'=' => (AMP_CARET_EQ, 3),
            b'&' if next == b'^' => (AMP_CARET, 2),
            b'&' if next == b'&' => (AMP_AMP, 2),
            b'&' if next == b'=' => (AMP_EQ, 2),
            b'&' => (AMP, 1),
            b'|' if next == b'|' => (PIPE_PIPE, 2),
            b'|' if next == b'=' => (PIPE_EQ, 2),
            b'|' => (PIPE, 1),
            0 => {
                self.error(start, start + 1, "invalid character NUL");
                (SyntaxKind::UNKNOWN, 1)
            }
            _ => {
                self.error(start, start + 1, format!("invalid character {:?}", char::from(byte)));
                (SyntaxKind::UNKNOWN, 1)
            }
        };
        self.pos = start + len;
        kind
    }

    fn identifier(&mut self, start: usize) -> SyntaxKind {
        loop {
            let rest = &self.text[self.pos..];
            self.pos +=
                rest.iter().position(|&b| !(b.is_ascii_alphanumeric() || b == b'_')).unwrap_or(rest.len());
            if self.peek(0) < 0x80 {
                break;
            }
            match decode(self.text, self.pos) {
                Some((c, len)) if c.is_alphanumeric() => self.pos += len,
                _ => break,
            }
        }
        keyword(&self.text[start..self.pos]).unwrap_or(IDENT)
    }

    /// Bytes from 0x80 on: a letter starts an identifier, anything else is invalid.
    fn non_ascii(&mut self, start: usize) -> SyntaxKind {
        match decode(self.text, start) {
            Some((c, _)) if c.is_alphabetic() => {
                self.pos = start;
                self.identifier(start)
            }
            Some((c, len)) => {
                self.pos = start + len;
                let message = if c == '\u{feff}' {
                    "invalid byte order mark".to_owned()
                } else {
                    format!("invalid character U+{:04X} {c:?}", u32::from(c))
                };
                self.error(start, self.pos, message);
                SyntaxKind::UNKNOWN
            }
            None => {
                self.error(start, start + 1, "invalid UTF-8 encoding");
                SyntaxKind::UNKNOWN
            }
        }
    }

    /// Integer, floating-point and imaginary literals. Digits are taken in any base and
    /// checked afterwards, so a malformed literal is still one token.
    fn number(&mut self, start: usize) -> SyntaxKind {
        self.pos = start;
        let mut kind = INT;
        let mut base = 10;
        // 0 for decimal, b'0' for a legacy octal literal such as 0755, or b'x', b'o', b'b'.
        let mut prefix = 0;
        let mut digits = Digits::default();
        if self.peek(0) != b'.' {
            if self.peek(0) == b'0' {
                self.pos += 1;
                (base, prefix) = match self.peek(0).to_ascii_lowercase() {
                    b'x' => (16, b'x'),
                    b'o' => (8, b'o'),
                    b'b' => (2, b'b'),
                    _ => {
                        digits.seen = true;
                        (8, b'0')
                    }
                };
                if prefix != b'0' {
                    self.pos += 1;
                }
            }
            self.digits(base, &mut digits);
        }
        if self.peek(0) == b'.' {
            kind = FLOAT;
            if prefix == b'o' || prefix == b'b' {
                self.error(
                    self.pos,
                    self.pos + 1,
                    format!("invalid radix point in {}", literal_name(prefix)),
                );
            }
            self.pos += 1;
            self.digits(base, &mut digits);
        }
        if !digits.seen {
            self.error(start, self.pos, format!("{} has no digits", literal_name(prefix)));
        }
        let exponent = self.peek(0).to_ascii_lowercase();
        if exponent == b'e' || exponent == b'p' {
            if exponent == b'e' && prefix != 0 && prefix != b'0' {
                self.error(self.pos, self.pos + 1, "'e' exponent requires decimal mantissa");
            } else if exponent == b'p' && prefix != b'x' {
                self.error(self.pos, self.pos + 1, "'p' exponent requires hexadecimal mantissa");
            }
            self.pos += 1;
            kind = FLOAT;
            if matches!(self.peek(0), b'+' | b'-') {
                self.pos += 1;
            }
            let mut exponent_digits = Digits::default();
            self.digits(10, &mut exponent_digits);
            digits.separator |= exponent_digits.separator;
            if !exponent_digits.seen {
                self.error(start, self.pos, "exponent has no digits");
            }
        } else if prefix == b'x' && kind == FLOAT {
            self.error(start, self.pos, "hexadecimal mantissa requires a 'p' exponent");
        }
        if self.peek(0) == b'i' {
            kind = IMAG;
            self.pos += 1;
        }
        if kind == INT
            && let Some(at) = digits.invalid
        {
            let digit = char::from(self.text[at]);
            self.error(at, at + 1, format!("invalid digit {digit:?} in {}", literal_name(prefix)));
        }
        if digits.separator
            && let Some(at) = invalid_separator(&self.text[start..self.pos])
        {
            self.error(start + at, start + at + 1, "'_' must separate successive digits");
        }
        kind
    }

    fn digits(&mut self, base: u32, digits: &mut Digits) {
        loop {
            let byte = self.peek(0);
            if byte == b'_' {
                digits.separator = true;
            } else if let Some(value) = char::from(byte).to_digit(16).filter(|&v| v < 10 || base == 16) {
                digits.seen = true;
                if value >= base && digits.invalid.is_none() {
                    digits.invalid = Some(self.pos);
                }
            } else {
                return;
            }
            self.pos += 1;
        }
    }

    fn string(&mut self, start: usize) -> SyntaxKind {
        loop {
            match self.peek_byte() {
                Some(b'"') => {
                    self.pos += 1;
                    break;
                }
                Some(b'\\') => {
                    self.pos += 1;
                    self.escape(b'"');
                }
                Some(b'\n') | None => {
                    self.error(start, self.pos, "string literal not terminated");
                    break;
                }
                Some(_) => {
                    let rest = &self.text[self.pos..];
                    self.pos +=
                        rest.iter().position(|&b| matches!(b, b'"' | b'\\' | b'\n')).unwrap_or(rest.len());
                }
            }
        }
        self.check_text(start, self.pos);
        STRING
    }

    fn raw_string(&mut self, start: usize) -> SyntaxKind {
        if let Some(end) = memchr(b'`', self.text, self.pos) {
            self.pos = end + 1;
        } else {
            self.pos = self.text.len();
            self.error(start, self.pos, "raw string literal not terminated");
        }
        self.check_text(start, self.pos);
        STRING
    }

    fn rune(&mut self, start: usize) -> SyntaxKind {
        let mut valid = true;
        let mut chars = 0;
        loop {
            match self.peek_byte() {
                Some(b'\'') => {
                    self.pos += 1;
                    break;
                }
                Some(b'\n') | None => {
                    self.error(start, self.pos, "rune literal not terminated");
                    valid = false;
                    break;
                }
                Some(byte) => {
                    self.pos += 1;
                    // Continuation bytes of UTF-8 do not start a character.
                    if byte & 0xc0 != 0x80 {
                        chars += 1;
                    }
                    if byte == b'\\' {
                        valid &= self.escape(b'\'');
                    }
                }
            }
        }
        if valid && chars != 1 {
            self.error(start, self.pos, "invalid rune literal");
        }
        self.check_text(start, self.pos);
        RUNE
    }

    fn peek_byte(&self) -> Option<u8> {
        self.text.get(self.pos).copied()
    }

    /// An escape sequence after the backslash. Returns whether it is valid.
    fn escape(&mut self, quote: u8) -> bool {
        let start = self.pos - 1;
        let (count, base, max) = match self.peek_byte() {
            Some(b'a' | b'b' | b'f' | b'n' | b'r' | b't' | b'v' | b'\\') => {
                self.pos += 1;
                return true;
            }
            Some(byte) if byte == quote => {
                self.pos += 1;
                return true;
            }
            Some(b'0'..=b'7') => (3, 8, 255),
            Some(b'x') => (2, 16, 255),
            Some(b'u') => (4, 16, 0x10_ffff),
            Some(b'U') => (8, 16, 0x10_ffff),
            Some(_) => {
                self.error(start, self.pos + 1, "unknown escape sequence");
                return false;
            }
            None => {
                self.error(start, self.pos, "escape sequence not terminated");
                return false;
            }
        };
        if base == 16 {
            self.pos += 1;
        }
        let mut value: u32 = 0;
        for _ in 0..count {
            let Some(digit) = self.peek_byte().and_then(|byte| char::from(byte).to_digit(base)) else {
                let message = if self.at_end() || self.peek(0) == b'\n' {
                    "escape sequence not terminated"
                } else {
                    "invalid character in escape sequence"
                };
                self.error(start, self.pos, message);
                return false;
            };
            value = value * base + digit;
            self.pos += 1;
        }
        if value > max || (0xd800..0xe000).contains(&value) {
            self.error(start, self.pos, "escape sequence is invalid Unicode code point");
            return false;
        }
        true
    }

    /// Reports invalid UTF-8 and NUL bytes inside a literal or comment.
    fn check_text(&mut self, start: usize, end: usize) {
        let text = &self.text[start..end];
        if text.is_ascii() && !text.contains(&0) {
            return;
        }
        let mut at = start;
        for chunk in text.utf8_chunks() {
            if let Some(nul) = chunk.valid().bytes().position(|byte| byte == 0) {
                self.error(at + nul, at + nul + 1, "invalid character NUL");
            }
            at += chunk.valid().len();
            if !chunk.invalid().is_empty() {
                self.error(at, at + chunk.invalid().len(), "invalid UTF-8 encoding");
                at += chunk.invalid().len();
            }
        }
    }
}

#[derive(Default)]
struct Digits {
    seen: bool,
    separator: bool,
    /// Offset of the first digit too large for the base.
    invalid: Option<usize>,
}

fn literal_name(prefix: u8) -> &'static str {
    match prefix {
        b'x' => "hexadecimal literal",
        b'o' | b'0' => "octal literal",
        b'b' => "binary literal",
        _ => "decimal literal",
    }
}

/// Offset of the first `_` in a number literal that does not separate two digits, where a
/// base prefix counts as a digit.
fn invalid_separator(literal: &[u8]) -> Option<usize> {
    /// What the previous byte was.
    #[derive(Clone, Copy, PartialEq)]
    enum Prev {
        Digit,
        Underscore,
        Other,
    }
    let lower = |i: usize| literal.get(i).map(u8::to_ascii_lowercase);
    let hex = lower(1) == Some(b'x');
    let (mut prev, mut i) = (Prev::Other, 0);
    if literal.len() >= 2 && literal[0] == b'0' && matches!(lower(1), Some(b'x' | b'o' | b'b')) {
        (prev, i) = (Prev::Digit, 2);
    }
    while i < literal.len() {
        let byte = literal[i];
        if byte == b'_' {
            if prev != Prev::Digit {
                return Some(i);
            }
            prev = Prev::Underscore;
        } else if byte.is_ascii_digit() || (hex && byte.is_ascii_hexdigit()) {
            prev = Prev::Digit;
        } else {
            if prev == Prev::Underscore {
                return Some(i - 1);
            }
            prev = Prev::Other;
        }
        i += 1;
    }
    (prev == Prev::Underscore).then(|| literal.len() - 1)
}

/// Whether a newline after a token of this kind ends the statement.
fn ends_line(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        IDENT
            | INT
            | FLOAT
            | IMAG
            | RUNE
            | STRING
            | BREAK_KW
            | CONTINUE_KW
            | FALLTHROUGH_KW
            | RETURN_KW
            | PLUS_PLUS
            | MINUS_MINUS
            | R_PAREN
            | R_BRACK
            | R_BRACE
    )
}

/// Comments that tell the toolchain something: compiler directives, line directives,
/// build constraints and cgo exports.
fn comment_class(comment: &[u8]) -> TriviaClass {
    const DIRECTIVES: [&[u8]; 5] = [b"//go:", b"//line ", b"/*line ", b"// +build", b"//export "];
    if DIRECTIVES.iter().any(|prefix| comment.starts_with(prefix)) {
        TriviaClass::Directive
    } else {
        TriviaClass::Comment
    }
}

/// The character starting at `at`, if the bytes there are valid UTF-8.
fn decode(text: &[u8], at: usize) -> Option<(char, usize)> {
    let window = &text[at..text.len().min(at + 4)];
    let valid = window.utf8_chunks().next()?.valid();
    let c = valid.chars().next()?;
    Some((c, c.len_utf8()))
}

/// The first `needle` at or after `from`. Comments and raw strings can be long, so this
/// looks at eight bytes at a time: after XOR with the needle repeated, a matching byte is
/// zero, and `(x - 0x01..) & !x & 0x80..` flags the first zero byte of a word.
fn memchr(needle: u8, text: &[u8], from: usize) -> Option<usize> {
    const ONES: u64 = u64::from_ne_bytes([0x01; 8]);
    const HIGHS: u64 = u64::from_ne_bytes([0x80; 8]);
    let pattern = ONES * u64::from(needle);
    let rest = text.get(from..)?;
    let (words, tail) = rest.as_chunks::<8>();
    for (index, word) in words.iter().enumerate() {
        let x = u64::from_le_bytes(*word) ^ pattern;
        let zeros = x.wrapping_sub(ONES) & !x & HIGHS;
        if zeros != 0 {
            return Some(from + index * 8 + zeros.trailing_zeros() as usize / 8);
        }
    }
    let base = from + words.len() * 8;
    tail.iter().position(|&byte| byte == needle).map(|i| base + i)
}

/// Start of the `*/` that ends a block comment, searching from `from`.
fn comment_end(text: &[u8], mut from: usize) -> Option<usize> {
    loop {
        let star = memchr(b'*', text, from)?;
        if text.get(star + 1) == Some(&b'/') {
            return Some(star);
        }
        from = star + 1;
    }
}
