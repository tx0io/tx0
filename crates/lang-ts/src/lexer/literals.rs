//! Numbers, strings, template literals and regular expressions.

use tx0_syntax::SyntaxKind;

use super::chars::{decode, is_id_start, line_break_len};
use super::{BAD_ESCAPE, Context, Lexer};
use crate::kind::*;

/// How an escape sequence went wrong, which decides whether it is an error at once (in a
/// string) or only outside tagged templates.
struct BadEscape {
    end: usize,
    message: &'static str,
}

impl Lexer<'_> {
    /// Numeric literals: decimal, `0x`, `0o` and `0b` integers, legacy octal, separators and
    /// the `n` suffix of bigints. The literal keeps everything that belongs to it; problems
    /// are reported as errors, as the TypeScript compiler does.
    pub(super) fn number(&mut self, start: usize) -> SyntaxKind {
        self.pos = start;
        let mut kind = NUMBER;
        let prefix = match (self.peek(0), self.peek(1).to_ascii_lowercase()) {
            (b'0', b'x') => Some((16, "hexadecimal digit expected")),
            (b'0', b'o') => Some((8, "octal digit expected")),
            (b'0', b'b') => Some((2, "binary digit expected")),
            _ => None,
        };
        if let Some((radix, missing)) = prefix {
            self.pos += 2;
            if !self.digits(radix) {
                self.error(start, self.pos, missing);
            }
            if self.peek(0) == b'n' {
                self.pos += 1;
                kind = BIGINT;
            }
        } else if self.peek(0) == b'0' && self.peek(1).is_ascii_digit() {
            self.pos += 1;
            let digits = self.pos;
            while self.peek(0).is_ascii_digit() {
                self.pos += 1;
            }
            if self.text[digits..self.pos].iter().all(|&b| b < b'8') {
                self.error(start, self.pos, "octal literals are not allowed; use the syntax `0o`");
                return kind;
            }
            self.error(start, self.pos, "decimals with leading zeros are not allowed");
            self.fraction_and_exponent(start);
        } else {
            if self.peek(0) != b'.' {
                if self.peek(0) == b'0' && self.peek(1) == b'_' {
                    self.error(start + 1, start + 2, "numeric separators are not allowed here");
                }
                self.digits(10);
            }
            let integer = self.fraction_and_exponent(start);
            if self.peek(0) == b'n' {
                if !integer {
                    self.error(start, self.pos + 1, "a bigint literal must be an integer");
                }
                self.pos += 1;
                kind = BIGINT;
            }
        }
        let next = self.peek(0);
        let identifier_follows = next.is_ascii_alphanumeric()
            || matches!(next, b'_' | b'$' | b'\\')
            || next >= 0x80 && decode(self.text, self.pos).is_some_and(|(c, _)| is_id_start(c));
        if identifier_follows {
            self.error(
                self.pos,
                self.pos + 1,
                "an identifier or keyword cannot immediately follow a numeric literal",
            );
        }
        kind
    }

    /// The optional fraction and exponent of a decimal literal. Returns whether there was
    /// neither.
    fn fraction_and_exponent(&mut self, start: usize) -> bool {
        let mut integer = true;
        if self.peek(0) == b'.' {
            integer = false;
            self.pos += 1;
            if self.peek(0) == b'_' {
                self.error(self.pos, self.pos + 1, "numeric separators are not allowed here");
            }
            self.digits(10);
        }
        if self.peek(0).eq_ignore_ascii_case(&b'e') {
            integer = false;
            self.pos += 1;
            if matches!(self.peek(0), b'+' | b'-') {
                self.pos += 1;
            }
            if self.peek(0) == b'_' {
                self.error(self.pos, self.pos + 1, "numeric separators are not allowed here");
            }
            if !self.digits(10) {
                self.error(start, self.pos, "digit expected");
            }
        }
        integer
    }

    /// Digits of `radix` with separators between them. Returns whether there was a digit.
    fn digits(&mut self, radix: u32) -> bool {
        let mut seen = false;
        let mut separator = false;
        loop {
            let byte = self.peek(0);
            if byte == b'_' {
                if separator {
                    self.error(
                        self.pos,
                        self.pos + 1,
                        "multiple consecutive numeric separators are not permitted",
                    );
                } else if !seen {
                    self.error(self.pos, self.pos + 1, "numeric separators are not allowed here");
                }
                separator = true;
            } else if char::from(byte).is_digit(radix) {
                seen = true;
                separator = false;
            } else {
                break;
            }
            self.pos += 1;
        }
        if separator {
            self.error(self.pos - 1, self.pos, "numeric separators are not allowed here");
        }
        seen
    }

    pub(super) fn string(&mut self, start: usize, quote: u8) -> SyntaxKind {
        loop {
            match self.text.get(self.pos) {
                Some(&byte) if byte == quote => {
                    self.pos += 1;
                    break;
                }
                Some(b'\\') => {
                    if let Err(bad) = self.escape() {
                        self.error(self.pos, bad.end, bad.message);
                        self.pos = bad.end;
                    }
                }
                Some(b'\n' | b'\r') | None => {
                    self.error(start, self.pos, "unterminated string literal");
                    break;
                }
                Some(_) => {
                    let rest = &self.text[self.pos..];
                    self.pos += rest
                        .iter()
                        .position(|&b| b == quote || matches!(b, b'\\' | b'\n' | b'\r'))
                        .unwrap_or(rest.len());
                }
            }
        }
        STRING
    }

    /// An escape sequence at the backslash at `self.pos`. On success, moves past it;
    /// otherwise leaves the position at the backslash and says where the bad sequence ends.
    fn escape(&mut self) -> Result<(), BadEscape> {
        let at = self.pos;
        let hex = |from: usize, count: usize| {
            let digits = self.text.get(from..from + count)?;
            digits.iter().all(u8::is_ascii_hexdigit).then_some(from + count)
        };
        let bad = |end: usize, message| Err(BadEscape { end, message });
        let end = match self.text.get(at + 1) {
            None => return bad(at + 1, "unterminated escape sequence"),
            Some(b'0') if !self.text.get(at + 2).is_some_and(u8::is_ascii_digit) => at + 2,
            Some(b'0'..=b'7') => {
                let mut end = at + 2;
                while end < at + 4 && self.text.get(end).is_some_and(|b| (b'0'..=b'7').contains(b)) {
                    end += 1;
                }
                return bad(end, "octal escape sequences are not allowed; use the syntax `\\x`");
            }
            Some(b'8' | b'9') => return bad(at + 2, "escape sequences `\\8` and `\\9` are not allowed"),
            Some(b'x') => match hex(at + 2, 2) {
                Some(end) => end,
                None => return bad(at + 2, "hexadecimal digit expected"),
            },
            Some(b'u') if self.text.get(at + 2) == Some(&b'{') => {
                let digits = at + 3;
                let mut end = digits;
                while self.text.get(end).is_some_and(u8::is_ascii_hexdigit) {
                    end += 1;
                }
                if end == digits {
                    return bad(end, "hexadecimal digit expected");
                }
                let value = self.text[digits..end].iter().try_fold(0u32, |value, &b| {
                    value
                        .checked_mul(16)?
                        .checked_add(char::from(b).to_digit(16)?)
                        .filter(|&v| v <= 0x10_ffff)
                });
                if value.is_none() {
                    return bad(
                        end,
                        "an extended Unicode escape value must be between 0x0 and 0x10FFFF inclusive",
                    );
                }
                if self.text.get(end) != Some(&b'}') {
                    return bad(end, "unterminated Unicode escape sequence");
                }
                end + 1
            }
            Some(b'u') => match hex(at + 2, 4) {
                Some(end) => end,
                None => return bad(at + 2, "hexadecimal digit expected"),
            },
            Some(_) => {
                // A line continuation, or any other character escaping itself.
                let breaks = line_break_len(self.text, at + 1);
                if breaks > 0 {
                    at + 1 + breaks
                } else {
                    at + 1 + decode(self.text, at + 1).map_or(1, |(_, len)| len)
                }
            }
        };
        self.pos = end;
        Ok(())
    }

    /// A template literal from its opening backtick.
    pub(super) fn template(&mut self, start: usize, flags: &mut u8) -> SyntaxKind {
        if self.template_part(start, flags) { TEMPLATE_HEAD } else { NO_SUBST_TEMPLATE }
    }

    /// The rest of a template literal after the `}` that ends a substitution.
    pub(super) fn template_continuation(&mut self, start: usize, flags: &mut u8) -> SyntaxKind {
        self.pos = start + 1;
        if self.template_part(start, flags) { TEMPLATE_MIDDLE } else { TEMPLATE_TAIL }
    }

    /// Characters of a template up to and including the closing backtick or the next `${`.
    /// Returns whether a substitution starts. Escape sequences that are invalid only mark
    /// the token, since they are allowed in tagged templates.
    fn template_part(&mut self, start: usize, flags: &mut u8) -> bool {
        loop {
            match self.text.get(self.pos) {
                Some(b'`') => {
                    self.pos += 1;
                    return false;
                }
                Some(b'$') if self.peek(1) == b'{' => {
                    self.pos += 2;
                    self.stack.push(Context::Template);
                    return true;
                }
                Some(b'\\') => {
                    if let Err(bad) = self.escape() {
                        *flags |= BAD_ESCAPE;
                        self.pos = bad.end.max(self.pos + 2).min(self.text.len());
                    }
                }
                Some(_) => self.pos += 1,
                None => {
                    self.error(start, self.pos, "unterminated template literal");
                    return false;
                }
            }
        }
    }

    /// A regular expression literal from its opening slash. Its pattern and flags are not
    /// checked here; the TypeScript compiler does not either while parsing.
    pub(super) fn regex(&mut self, start: usize) -> SyntaxKind {
        let mut in_class = false;
        loop {
            let at = self.pos;
            if at >= self.text.len() || line_break_len(self.text, at) > 0 {
                self.error(start, at, "unterminated regular expression literal");
                return REGEX;
            }
            match self.text[at] {
                b'\\' => {
                    self.pos += 1;
                    if self.pos < self.text.len() && line_break_len(self.text, self.pos) == 0 {
                        self.pos += decode(self.text, self.pos).map_or(1, |(_, len)| len);
                    }
                }
                b'[' => {
                    in_class = true;
                    self.pos += 1;
                }
                b']' => {
                    in_class = false;
                    self.pos += 1;
                }
                b'/' if !in_class => {
                    self.pos += 1;
                    break;
                }
                _ => self.pos += 1,
            }
        }
        if let Some(flags_end) = super::chars::word(self.text, self.pos) {
            self.pos = flags_end;
        }
        REGEX
    }
}
