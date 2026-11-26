//! The lexical layer: whitespace, newlines, comments, keys, strings and the words that make up
//! numbers, booleans and date-times.
//!
//! The cursor works on the bytes of a `&str` and stops only at ASCII bytes or at the end, so
//! every slice it takes of the text falls on character boundaries.

use crate::ErrorKind;
use crate::error::{Fault, Scan};

pub(crate) struct Cursor<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pub(crate) at: usize,
}

/// Characters of bare keys.
fn is_bare(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

/// Control characters other than tab, which TOML allows neither in comments nor in strings.
fn is_control(byte: u8) -> bool {
    (byte < 0x20 && byte != b'\t') || byte == 0x7f
}

/// A key: its parts and the offsets where they start.
pub(crate) type RawKey = (Vec<(String, usize)>, (String, usize));

impl<'a> Cursor<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self { text, bytes: text.as_bytes(), at: 0 }
    }

    pub(crate) fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn peek_at(&self, ahead: usize) -> Option<u8> {
        self.bytes.get(self.at + ahead).copied()
    }

    fn starts_with(&self, prefix: &[u8]) -> bool {
        self.bytes[self.at..].starts_with(prefix)
    }

    /// Consumes `byte` if it is next.
    pub(crate) fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        if found {
            self.at += 1;
        }
        found
    }

    pub(crate) fn spaces(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.at += 1;
        }
    }

    /// Consumes a line feed or a carriage return and line feed, and says whether there was one.
    pub(crate) fn newline(&mut self) -> Scan<bool> {
        match self.peek() {
            Some(b'\n') => self.at += 1,
            Some(b'\r') if self.peek_at(1) == Some(b'\n') => self.at += 2,
            Some(b'\r') => return Err(self.control("in a line ending")),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Consumes a comment, if one starts here, up to the end of its line.
    pub(crate) fn comment(&mut self) -> Scan<()> {
        if self.peek() != Some(b'#') {
            return Ok(());
        }
        self.at += 1;
        loop {
            match self.peek() {
                None | Some(b'\n') => return Ok(()),
                Some(b'\r') if self.peek_at(1) == Some(b'\n') => return Ok(()),
                Some(byte) if is_control(byte) => return Err(self.control("in a comment")),
                Some(_) => self.at += 1,
            }
        }
    }

    /// The error for the control character at the cursor, found `place`.
    fn control(&self, place: &str) -> Fault {
        let message = match self.peek() {
            Some(b'\r') => "a carriage return must be followed by a line feed".to_owned(),
            Some(byte) => format!("control character U+{byte:04X} {place}"),
            None => "unexpected end of input".to_owned(),
        };
        Fault::new(ErrorKind::ControlCharacter, self.at, message)
    }

    /// The error for finding something other than `expected` at the cursor.
    pub(crate) fn unexpected(&self, expected: &str) -> Fault {
        let found = self.text.get(self.at..).and_then(|rest| rest.chars().next());
        let (kind, found) = match found {
            None => (ErrorKind::UnexpectedEnd, "the end of the input".to_owned()),
            Some('\n' | '\r') => (ErrorKind::UnexpectedCharacter, "the end of the line".to_owned()),
            Some(c) if c.is_control() => (ErrorKind::ControlCharacter, format!("U+{:04X}", u32::from(c))),
            Some(c) => (ErrorKind::UnexpectedCharacter, format!("`{c}`")),
        };
        Fault::new(kind, self.at, format!("expected {expected}, found {found}"))
    }

    /// A key of one or more parts separated by dots, and the spaces after it.
    pub(crate) fn key(&mut self) -> Scan<RawKey> {
        let mut parents = Vec::new();
        loop {
            let at = self.at;
            let name = self.simple_key()?;
            self.spaces();
            if !self.eat(b'.') {
                return Ok((parents, (name, at)));
            }
            self.spaces();
            parents.push((name, at));
        }
    }

    /// A bare key or a single-line quoted one.
    pub(crate) fn simple_key(&mut self) -> Scan<String> {
        match self.peek() {
            Some(b'"') => self.basic(),
            Some(b'\'') => self.literal(),
            Some(byte) if is_bare(byte) => {
                let start = self.at;
                while self.peek().is_some_and(is_bare) {
                    self.at += 1;
                }
                Ok(self.text[start..self.at].to_owned())
            }
            _ => Err(self.unexpected("a key")),
        }
    }

    /// A string in any of its four forms.
    pub(crate) fn string(&mut self) -> Scan<String> {
        if self.starts_with(b"\"\"\"") {
            self.multiline(b'"')
        } else if self.starts_with(b"'''") {
            self.multiline(b'\'')
        } else if self.peek() == Some(b'"') {
            self.basic()
        } else {
            self.literal()
        }
    }

    /// Copies the characters up to the next quote, backslash or control character.
    fn run(&mut self, quote: u8, out: &mut String) {
        let start = self.at;
        while let Some(byte) = self.peek() {
            if byte == quote || byte == b'\\' || is_control(byte) {
                break;
            }
            self.at += 1;
        }
        out.push_str(&self.text[start..self.at]);
    }

    /// `"..."`.
    fn basic(&mut self) -> Scan<String> {
        self.at += 1;
        let mut out = String::new();
        loop {
            self.run(b'"', &mut out);
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => self.escape(&mut out)?,
                Some(b'\n' | b'\r') | None => return Err(self.unexpected("`\"` to end the string")),
                Some(_) => return Err(self.control("in a string")),
            }
        }
    }

    /// `'...'`. A backslash is an ordinary character here.
    fn literal(&mut self) -> Scan<String> {
        self.at += 1;
        let mut out = String::new();
        loop {
            self.run(b'\'', &mut out);
            match self.peek() {
                Some(b'\'') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.at += 1;
                    out.push('\\');
                }
                Some(b'\n' | b'\r') | None => return Err(self.unexpected("`'` to end the string")),
                Some(_) => return Err(self.control("in a string")),
            }
        }
    }

    /// `"""..."""` or `'''...'''`, depending on `quote`.
    ///
    /// A newline right after the opening quotes is not part of the string, and every newline
    /// inside reads as a line feed, so the value does not depend on how a file's lines end.
    fn multiline(&mut self, quote: u8) -> Scan<String> {
        let basic = quote == b'"';
        self.at += 3;
        self.newline()?;
        let mut out = String::new();
        loop {
            self.run(quote, &mut out);
            match self.peek() {
                Some(byte) if byte == quote => {
                    if self.quotes(quote, &mut out)? {
                        return Ok(out);
                    }
                }
                Some(b'\\') if basic => {
                    if !self.line_ending_backslash()? {
                        self.escape(&mut out)?;
                    }
                }
                Some(b'\\') => {
                    self.at += 1;
                    out.push('\\');
                }
                Some(b'\n' | b'\r') => {
                    self.newline()?;
                    out.push('\n');
                }
                None => {
                    let closing =
                        if basic { "`\"\"\"` to end the string" } else { "`'''` to end the string" };
                    return Err(self.unexpected(closing));
                }
                Some(_) => return Err(self.control("in a string")),
            }
        }
    }

    /// Reads a run of quotes inside a multi-line string and says whether it ended the string.
    /// Three quotes end it, and up to two more before them belong to the content.
    fn quotes(&mut self, quote: u8, out: &mut String) -> Scan<bool> {
        let start = self.at;
        while self.peek() == Some(quote) {
            self.at += 1;
        }
        let count = self.at - start;
        if count > 5 {
            let message = "a string cannot contain three quotes in a row; escape one of them";
            return Err(Fault::new(ErrorKind::UnexpectedCharacter, start, message));
        }
        let content = if count >= 3 { count - 3 } else { count };
        out.extend(std::iter::repeat_n(char::from(quote), content));
        Ok(count >= 3)
    }

    /// At a backslash in a multi-line basic string: if only spaces follow it on its line, skips
    /// it with all whitespace and newlines after it and returns true.
    fn line_ending_backslash(&mut self) -> Scan<bool> {
        let mut ahead = self.at + 1;
        while matches!(self.bytes.get(ahead), Some(b' ' | b'\t')) {
            ahead += 1;
        }
        if !matches!(self.bytes.get(ahead), Some(b'\n' | b'\r')) {
            return Ok(false);
        }
        self.at = ahead;
        loop {
            self.spaces();
            if !self.newline()? {
                return Ok(true);
            }
        }
    }

    /// An escape sequence, at its backslash.
    fn escape(&mut self, out: &mut String) -> Scan<()> {
        let start = self.at;
        self.at += 1;
        let c = match self.peek() {
            Some(b'b') => '\u{8}',
            Some(b't') => '\t',
            Some(b'n') => '\n',
            Some(b'f') => '\u{c}',
            Some(b'r') => '\r',
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'u') => return self.unicode(start, 4, out),
            Some(b'U') => return self.unicode(start, 8, out),
            _ => {
                let message =
                    "invalid escape; the escapes are \\b \\t \\n \\f \\r \\\" \\\\ \\uXXXX and \\UXXXXXXXX";
                return Err(Fault::new(ErrorKind::InvalidEscape, start, message));
            }
        };
        self.at += 1;
        out.push(c);
        Ok(())
    }

    /// `\u` with four hexadecimal digits or `\U` with eight, naming a Unicode scalar value.
    fn unicode(&mut self, start: usize, digits: usize, out: &mut String) -> Scan<()> {
        self.at += 1;
        let mut code = 0;
        for _ in 0..digits {
            let Some(digit) = self.peek().and_then(|byte| char::from(byte).to_digit(16)) else {
                let message = if digits == 4 {
                    "expected four hexadecimal digits after \\u"
                } else {
                    "expected eight hexadecimal digits after \\U"
                };
                return Err(Fault::new(ErrorKind::InvalidEscape, start, message));
            };
            code = code * 16 + digit;
            self.at += 1;
        }
        let c = char::from_u32(code).ok_or_else(|| {
            Fault::new(ErrorKind::InvalidEscape, start, format!("U+{code:04X} is not a Unicode scalar value"))
        })?;
        out.push(c);
        Ok(())
    }

    /// The word of a number, boolean or date-time: a run of letters, digits and `_ + - . :`.
    /// A date followed by a space and a digit continues with the time, as in
    /// `1979-05-27 07:32:00`.
    pub(crate) fn word(&mut self) -> &'a [u8] {
        let start = self.at;
        loop {
            while self.peek().is_some_and(|b| b.is_ascii_alphanumeric() || b"_+-.:".contains(&b)) {
                self.at += 1;
            }
            let word = &self.bytes[start..self.at];
            let date = word.len() == 10 && word[4] == b'-' && word[7] == b'-';
            if !(date && self.peek() == Some(b' ') && self.peek_at(1).is_some_and(|b| b.is_ascii_digit())) {
                return word;
            }
            self.at += 1;
        }
    }

    pub(crate) fn at_end(&self) -> bool {
        self.at >= self.bytes.len()
    }
}
