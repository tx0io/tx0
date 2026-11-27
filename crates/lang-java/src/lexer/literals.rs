//! Numbers, characters, strings and text blocks.

use tx0_syntax::SyntaxKind;

use super::Lexer;
use super::chars::decode;
use crate::kind::*;

impl Lexer<'_> {
    /// A numeric literal starting at `start`, whose first byte is consumed.
    pub(super) fn number(&mut self, start: usize) -> SyntaxKind {
        let first = self.src[start];
        if first == b'0' && matches!(self.peek(0), b'x' | b'X') {
            self.pos += 1;
            return self.hex_number(start);
        }
        if first == b'0' && matches!(self.peek(0), b'b' | b'B') {
            self.pos += 1;
            return self.binary_number(start);
        }
        let mut float = first == b'.';
        self.digits(10);
        // As in the compiler, a `.` after digits always belongs to the number: `1.` is a
        // number, and `1.foo` is `1.` followed by `foo`.
        if !float && self.peek(0) == b'.' {
            float = true;
            self.pos += 1;
            self.digits(10);
        }
        if matches!(self.peek(0), b'e' | b'E') {
            float = true;
            self.exponent(start);
        }
        match self.peek(0) {
            b'f' | b'F' | b'd' | b'D' => {
                float = true;
                self.pos += 1;
            }
            b'l' | b'L' if !float => self.pos += 1,
            _ => {}
        }
        let text = &self.src[start..self.pos];
        if has_bad_underscore(text, false) {
            self.error(start, self.pos, "illegal underscore");
        } else if !float
            && text.len() > 1
            && text[0] == b'0'
            && text.iter().any(|&b| matches!(b, b'8' | b'9'))
        {
            self.error(start, self.pos, "illegal digit in an octal literal");
        }
        if float { FLOAT_LITERAL } else { INT_LITERAL }
    }

    fn hex_number(&mut self, start: usize) -> SyntaxKind {
        let digits_start = self.pos;
        self.digits(16);
        let mut float = false;
        let mut digits = self.pos > digits_start;
        if self.peek(0) == b'.' {
            float = true;
            self.pos += 1;
            let fraction = self.pos;
            self.digits(16);
            digits |= self.pos > fraction;
        }
        if matches!(self.peek(0), b'p' | b'P') {
            float = true;
            self.exponent(start);
            if matches!(self.peek(0), b'f' | b'F' | b'd' | b'D') {
                self.pos += 1;
            }
        } else if float {
            self.error(start, self.pos, "malformed floating-point literal");
        } else if matches!(self.peek(0), b'l' | b'L') {
            self.pos += 1;
        }
        if !digits {
            self.error(start, self.pos, "hexadecimal numbers must contain at least one hexadecimal digit");
        } else if has_bad_underscore(&self.src[start..self.pos], true) {
            self.error(start, self.pos, "illegal underscore");
        }
        if float { FLOAT_LITERAL } else { INT_LITERAL }
    }

    fn binary_number(&mut self, start: usize) -> SyntaxKind {
        let digits_start = self.pos;
        self.digits(10);
        let digits = &self.src[digits_start..self.pos];
        if digits.is_empty() {
            self.error(start, self.pos, "binary numbers must contain at least one binary digit");
        } else if digits.iter().any(|&b| b != b'0' && b != b'1' && b != b'_') {
            self.error(start, self.pos, "illegal digit in a binary literal");
        } else if has_bad_underscore(&self.src[start..self.pos], false) {
            self.error(start, self.pos, "illegal underscore");
        }
        if matches!(self.peek(0), b'l' | b'L') {
            self.pos += 1;
        }
        INT_LITERAL
    }

    /// Digits of the radix and underscores.
    fn digits(&mut self, radix: u32) {
        while let Some(&byte) = self.src.get(self.pos) {
            if byte == b'_' || char::from(byte).is_digit(radix) {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    /// An exponent: `e` or `p`, an optional sign and digits.
    fn exponent(&mut self, start: usize) {
        self.pos += 1;
        if matches!(self.peek(0), b'+' | b'-') {
            self.pos += 1;
        }
        let digits = self.pos;
        self.digits(10);
        if self.pos == digits {
            self.error(start, self.pos, "malformed floating-point literal");
        }
    }

    /// A string literal or a text block, from its opening `"`, which is consumed.
    pub(super) fn string(&mut self, start: usize) -> SyntaxKind {
        if self.peek(0) == b'"' && self.peek(1) == b'"' {
            self.pos += 2;
            return self.text_block(start);
        }
        loop {
            match self.src.get(self.pos) {
                Some(b'"') => {
                    self.pos += 1;
                    return STRING_LITERAL;
                }
                Some(b'\\') => self.escape(false),
                Some(b'\n' | b'\r') | None => {
                    self.error(start, self.pos, "unclosed string literal");
                    return STRING_LITERAL;
                }
                Some(_) => self.pos += 1,
            }
        }
    }

    fn text_block(&mut self, start: usize) -> SyntaxKind {
        while matches!(self.peek(0), b' ' | b'\t' | 0x0c) {
            self.pos += 1;
        }
        if !matches!(self.peek(0), b'\n' | b'\r') {
            self.error(
                start,
                self.pos,
                "illegal text block open delimiter sequence, missing line terminator",
            );
        }
        loop {
            match self.src.get(self.pos) {
                Some(b'"') if self.peek(1) == b'"' && self.peek(2) == b'"' => {
                    self.pos += 3;
                    return TEXT_BLOCK;
                }
                Some(b'\\') => self.escape(true),
                Some(_) => self.pos += 1,
                None => {
                    self.error(start, self.pos, "unclosed text block");
                    return TEXT_BLOCK;
                }
            }
        }
    }

    /// A character literal, from its opening `'`, which is consumed.
    pub(super) fn char_literal(&mut self, start: usize) -> SyntaxKind {
        match self.src.get(self.pos) {
            Some(b'\'') => {
                self.pos += 1;
                self.error(start, self.pos, "empty character literal");
                return CHAR_LITERAL;
            }
            Some(b'\n' | b'\r') | None => {
                self.error(start, self.pos, "illegal line end in character literal");
                return CHAR_LITERAL;
            }
            Some(b'\\') => self.escape(false),
            Some(&byte) => {
                // An encoded lone surrogate from an escape is not valid UTF-8, but one
                // character all the same.
                let lead_len = match byte {
                    0xc0..=0xdf => 2,
                    0xe0..=0xef => 3,
                    0xf0..=0xf7 => 4,
                    _ => 1,
                };
                let len =
                    if byte < 0x80 { 1 } else { decode(self.src, self.pos).map_or(lead_len, |(_, len)| len) };
                let len = len.min(self.src.len() - self.pos);
                if len == 4 {
                    self.error(start, self.pos + len, "character literals hold one UTF-16 code unit");
                }
                self.pos += len;
            }
        }
        if self.peek(0) == b'\'' {
            self.pos += 1;
        } else {
            self.error(start, self.pos, "unclosed character literal");
        }
        CHAR_LITERAL
    }

    /// An escape sequence in a literal, from its backslash. A line break after the
    /// backslash continues the line in a text block.
    fn escape(&mut self, text_block: bool) {
        let start = self.pos;
        self.pos += 1;
        match self.src.get(self.pos) {
            Some(b'b' | b't' | b'n' | b'f' | b'r' | b's' | b'"' | b'\'' | b'\\') => self.pos += 1,
            Some(&digit @ b'0'..=b'7') => {
                let max = if digit <= b'3' { 3 } else { 2 };
                let mut count = 0;
                while count < max && matches!(self.peek(0), b'0'..=b'7') {
                    self.pos += 1;
                    count += 1;
                }
            }
            Some(b'\n') if text_block => self.pos += 1,
            Some(b'\r') if text_block => {
                self.pos += 1;
                if self.peek(0) == b'\n' {
                    self.pos += 1;
                }
            }
            _ => self.error(start, self.pos, "illegal escape character"),
        }
    }
}

/// Whether an underscore in a number stands anywhere but between two digits.
fn has_bad_underscore(text: &[u8], hex: bool) -> bool {
    let digit = |at: Option<&u8>| {
        at.is_some_and(|&b| b == b'_' || if hex { b.is_ascii_hexdigit() } else { b.is_ascii_digit() })
    };
    text.iter()
        .enumerate()
        .any(|(i, &b)| b == b'_' && !(i > 0 && digit(text.get(i - 1)) && digit(text.get(i + 1))))
}
