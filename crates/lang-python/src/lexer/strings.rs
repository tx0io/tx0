//! String literals, and the literal parts of f-strings and t-strings.
//!
//! A plain string is one token, prefix and quotes included. An f-string or t-string is
//! split into tokens: the start token covers the prefix and opening quotes and pushes
//! [`Nest::Text`]; literal text up to a replacement field is a middle token; `{` pushes
//! [`Nest::Field`], whose `:` turns it into [`Nest::Spec`]; and the closing quotes are the
//! end token. Escape sequences are checked where `CPython` rejects them; unknown escapes
//! are only a warning there and pass here.

use tx0_syntax::SyntaxKind;

use super::{Lexer, Nest, StrMode};
use crate::kind::*;

/// Format specifications may hold replacement fields with format specifications of their
/// own, two levels deep.
const MAX_SPEC_NESTING: usize = 2;

/// What a string prefix says: whether the string is raw, and what kind of string it is.
#[derive(Clone, Copy, Default)]
pub(super) struct Prefix {
    raw: bool,
    kind: StrKind,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum StrKind {
    #[default]
    Text,
    /// Text with the redundant prefix `u`, which cannot be raw.
    Unicode,
    Bytes,
    Format,
    Template,
}

impl Prefix {
    /// The prefix spelled by `word`, if it is one: `r`, `u`, `b`, `f` or `t`, or `r`
    /// together with one of `b`, `f` and `t`, in any order and case.
    pub(super) fn parse(word: &[u8]) -> Option<Self> {
        if word.len() > 2 {
            return None;
        }
        let mut prefix = Self::default();
        for &byte in word {
            let kind = match byte.to_ascii_lowercase() {
                b'r' if !prefix.raw => {
                    prefix.raw = true;
                    continue;
                }
                b'u' => StrKind::Unicode,
                b'b' => StrKind::Bytes,
                b'f' => StrKind::Format,
                b't' => StrKind::Template,
                _ => return None,
            };
            if prefix.kind != StrKind::Text {
                return None;
            }
            prefix.kind = kind;
        }
        (!(prefix.raw && prefix.kind == StrKind::Unicode)).then_some(prefix)
    }
}

impl Lexer<'_> {
    /// A string literal whose prefix ends at the current position, before the quote.
    pub(super) fn string_with_prefix(&mut self, start: usize, prefix: Prefix) -> SyntaxKind {
        let quote = self.text[self.pos];
        let triple = self.peek(1) == quote && self.peek(2) == quote;
        self.pos += if triple { 3 } else { 1 };
        if matches!(prefix.kind, StrKind::Format | StrKind::Template) {
            let template = prefix.kind == StrKind::Template;
            self.nest.push(Nest::Text(StrMode { quote, triple, raw: prefix.raw, template }));
            return if template { TSTRING_START } else { FSTRING_START };
        }
        let bytes = prefix.kind == StrKind::Bytes;
        let body = self.pos;
        loop {
            let rest = &self.text[self.pos..];
            let Some(skip) = rest.iter().position(|&b| b == quote || matches!(b, b'\\' | b'\n' | b'\r'))
            else {
                self.pos = self.text.len();
                self.unterminated(start, triple, "string");
                break;
            };
            self.pos += skip;
            match self.text[self.pos] {
                b'\\' => {
                    self.pos += 1;
                    if prefix.raw {
                        self.skip_escaped();
                    } else {
                        self.escape(bytes);
                    }
                }
                b'\n' | b'\r' if !triple => {
                    self.unterminated(start, triple, "string");
                    break;
                }
                b'\n' | b'\r' => self.pos += 1,
                _ => {
                    if !triple {
                        self.pos += 1;
                        break;
                    }
                    if self.text[self.pos..].starts_with(&[quote; 3]) {
                        self.pos += 3;
                        break;
                    }
                    self.pos += 1;
                }
            }
        }
        self.check_text(start, self.pos);
        if bytes && !self.text[body..self.pos].is_ascii() {
            self.error(start, self.pos, "bytes can only contain ASCII literal characters");
        }
        STRING
    }

    /// Literal text of an f-string or t-string, up to a replacement field or the closing
    /// quotes. Doubled braces stand for one brace and are part of the text.
    pub(super) fn string_text(&mut self, mode: StrMode) {
        let (middle, end) = mode.kinds();
        let start = self.pos;
        loop {
            let Some(skip) = self.find_special(mode) else {
                self.pos = self.text.len();
                self.middle(start, middle);
                self.unterminated(start, mode.triple, if mode.template { "t-string" } else { "f-string" });
                self.nest.pop();
                return;
            };
            self.pos += skip;
            match self.text[self.pos] {
                b'{' if self.peek(1) == b'{' => self.pos += 2,
                b'{' => {
                    self.middle(start, middle);
                    self.open_field(mode);
                    return;
                }
                b'}' if self.peek(1) == b'}' => self.pos += 2,
                b'}' => {
                    self.error(self.pos, self.pos + 1, "f-string: single '}' is not allowed");
                    self.pos += 1;
                }
                b'\\' => self.string_escape(mode),
                b'\n' | b'\r' if !mode.triple => {
                    self.middle(start, middle);
                    self.unterminated(start, false, if mode.template { "t-string" } else { "f-string" });
                    self.nest.pop();
                    return;
                }
                b'\n' | b'\r' => self.pos += 1,
                _ => {
                    let len = if mode.triple { 3 } else { 1 };
                    if self.text[self.pos..].starts_with(&[mode.quote; 3][..len]) {
                        self.middle(start, middle);
                        let at = self.pos;
                        self.pos += len;
                        self.push(end, at);
                        self.nest.pop();
                        return;
                    }
                    self.pos += 1;
                }
            }
        }
    }

    /// The format specification of a replacement field, up to a nested field or the `}`
    /// that ends the field. Braces are not doubled here: `{` always opens a field.
    pub(super) fn spec_text(&mut self, mode: StrMode) {
        let (middle, _) = mode.kinds();
        let start = self.pos;
        loop {
            let Some(skip) = self.find_special(mode) else {
                self.pos = self.text.len();
                self.middle(start, middle);
                self.nest.pop();
                return;
            };
            self.pos += skip;
            match self.text[self.pos] {
                b'{' => {
                    self.middle(start, middle);
                    let specs = self.nest.iter().rev().take_while(|nest| !matches!(nest, Nest::Text(_)));
                    if specs.filter(|nest| matches!(nest, Nest::Spec(_))).count() > MAX_SPEC_NESTING {
                        self.error(self.pos, self.pos + 1, "f-string: expressions nested too deeply");
                    }
                    self.open_field(mode);
                    return;
                }
                b'}' => {
                    self.middle(start, middle);
                    let at = self.pos;
                    self.pos += 1;
                    self.push(R_BRACE, at);
                    self.nest.pop();
                    return;
                }
                b'\\' => self.string_escape(mode),
                b'\n' | b'\r' if !mode.triple => {
                    self.middle(start, middle);
                    self.error(
                        self.pos,
                        self.pos,
                        "f-string: newlines are not allowed in format specifiers for single quoted f-strings",
                    );
                    // The string is broken; what follows the line break is code again.
                    self.nest.pop();
                    if matches!(self.nest.last(), Some(Nest::Text(_))) {
                        self.nest.pop();
                    }
                    return;
                }
                b'\n' | b'\r' => self.pos += 1,
                _ => {
                    let len = if mode.triple { 3 } else { 1 };
                    if self.text[self.pos..].starts_with(&[mode.quote; 3][..len]) {
                        self.middle(start, middle);
                        self.error(self.pos, self.pos, "f-string: expecting '}'");
                        self.nest.pop();
                        return;
                    }
                    self.pos += 1;
                }
            }
        }
    }

    /// Distance to the next byte that may end a run of literal text.
    fn find_special(&self, mode: StrMode) -> Option<usize> {
        self.text[self.pos..]
            .iter()
            .position(|&b| b == mode.quote || matches!(b, b'{' | b'}' | b'\\' | b'\n' | b'\r'))
    }

    fn open_field(&mut self, mode: StrMode) {
        let at = self.pos;
        self.pos += 1;
        self.push(L_BRACE, at);
        self.nest.push(Nest::Field(mode));
    }

    /// A backslash in an f-string or t-string. It never hides a brace, which still opens
    /// or closes a field.
    fn string_escape(&mut self, mode: StrMode) {
        self.pos += 1;
        match self.peek(0) {
            b'{' | b'}' => {}
            _ if mode.raw => self.skip_escaped(),
            _ => self.escape(false),
        }
    }

    /// Text that is not empty becomes a middle token.
    fn middle(&mut self, start: usize, kind: SyntaxKind) {
        if self.pos > start {
            self.check_text(start, self.pos);
            self.push(kind, start);
        }
    }

    fn unterminated(&mut self, start: usize, triple: bool, what: &str) {
        let triple = if triple { "triple-quoted " } else { "" };
        self.error(start, self.pos, format!("unterminated {triple}{what} literal"));
    }

    /// Skips the character after a backslash in a raw string: a backslash keeps a quote
    /// or a line break from ending the string even there.
    fn skip_escaped(&mut self) {
        if self.text[self.pos..].starts_with(b"\r\n") {
            self.pos += 2;
        } else if self.pos < self.text.len() {
            self.pos += 1;
        }
    }

    /// An escape sequence after the backslash, in a string or in bytes.
    fn escape(&mut self, bytes: bool) {
        let start = self.pos - 1;
        let Some(&byte) = self.text.get(self.pos) else { return };
        self.pos += 1;
        let (digits, name) = match byte {
            b'\r' => {
                self.eat(b'\n');
                return;
            }
            b'x' => (2, "\\xXX"),
            b'u' if !bytes => (4, "\\uXXXX"),
            b'U' if !bytes => (8, "\\UXXXXXXXX"),
            b'N' if !bytes => {
                self.named_escape(start);
                return;
            }
            _ => return,
        };
        let mut value: u32 = 0;
        for _ in 0..digits {
            let Some(digit) = char::from(self.peek(0)).to_digit(16) else {
                self.error(start, self.pos, format!("truncated {name} escape"));
                return;
            };
            value = value * 16 + digit;
            self.pos += 1;
        }
        if value > 0x10_ffff {
            self.error(start, self.pos, "illegal Unicode character");
        }
    }

    /// `\N{name}`. Whether the name exists is not checked.
    fn named_escape(&mut self, start: usize) {
        let rest = &self.text[self.pos..];
        let len = if rest.first() == Some(&b'{') {
            rest[1..].iter().position(|&b| !(b.is_ascii_alphanumeric() || b == b' ' || b == b'-'))
        } else {
            None
        };
        match len {
            Some(len) if len > 0 && rest[1 + len] == b'}' => self.pos += len + 2,
            _ => self.error(start, self.pos, "malformed \\N character escape"),
        }
    }
}
