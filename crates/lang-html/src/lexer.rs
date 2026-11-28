//! The HTML lexer, after the tokenization chapter of the HTML Living Standard.
//!
//! One pass over the bytes. Outside tags the lexer reads character data, comments, doctypes
//! and CDATA sections; inside a tag it reads the tag name and the attributes. After the
//! start tag of a raw text element, such as `script` or `textarea`, everything up to the
//! matching end tag is one `RAW_TEXT` token, whatever it contains. A `<` that starts no
//! tag is text, as browsers read it. Every byte ends up in a token or a trivia piece.

use tx0_syntax::{Lexed, TriviaClass};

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

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c')
}

/// Finds `needle` in `haystack` from `from` on.
fn find(haystack: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    let first = needle[0];
    let mut at = from;
    while at + needle.len() <= haystack.len() {
        let offset = haystack[at..].iter().position(|&b| b == first)?;
        at += offset;
        if haystack[at..].starts_with(needle) {
            return Some(at);
        }
        at += 1;
    }
    None
}

impl Lexer<'_> {
    fn run(&mut self) {
        if self.text.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        while self.pos < self.text.len() {
            self.data();
        }
        self.out.finish(self.text.len());
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.text.get(self.pos + ahead).copied().unwrap_or(0)
    }

    fn whitespace(&mut self) {
        let start = self.pos;
        while self.pos < self.text.len() && is_space(self.text[self.pos]) {
            self.pos += 1;
        }
        if self.pos > start {
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
        }
    }

    /// Whether a `<` at `at` starts markup rather than text.
    fn markup_at(&self, at: usize) -> bool {
        match self.text.get(at + 1).copied() {
            Some(b'!' | b'?') => true,
            Some(b'/') => self.text.get(at + 2).is_some_and(u8::is_ascii_alphabetic),
            Some(byte) => byte.is_ascii_alphabetic(),
            None => false,
        }
    }

    /// One piece of content: whitespace, text, a comment, a doctype or a tag.
    fn data(&mut self) {
        self.whitespace();
        if self.pos >= self.text.len() {
            return;
        }
        let start = self.pos;
        if self.text[start] == b'<' && self.markup_at(start) {
            self.markup();
            return;
        }
        // Text up to the next markup, without trailing whitespace.
        let mut end = start + 1;
        while let Some(offset) = self.text[end..].iter().position(|&b| b == b'<') {
            end += offset;
            if self.markup_at(end) {
                break;
            }
            end += 1;
        }
        if end >= self.text.len() || self.text[end] != b'<' {
            end = self.text.len();
        }
        let mut trimmed = end;
        while trimmed > start && is_space(self.text[trimmed - 1]) {
            trimmed -= 1;
        }
        self.out.token(TEXT, start);
        self.pos = trimmed;
    }

    fn markup(&mut self) {
        let start = self.pos;
        let rest = &self.text[start..];
        if rest.starts_with(b"<!--") {
            self.comment();
        } else if rest.len() >= 9 && rest[2..9].eq_ignore_ascii_case(b"doctype") {
            self.until_after(b">", "the doctype is not closed with `>`");
            self.out.token(DOCTYPE, start);
        } else if rest.starts_with(b"<![CDATA[") {
            self.pos += 9;
            self.until_after(b"]]>", "the CDATA section is not closed with `]]>`");
            self.out.token(CDATA, start);
        } else if rest[1] == b'!' || rest[1] == b'?' {
            // A bogus comment, such as `<?xml ...?>` or `<![endif]>`, runs to the next `>`.
            self.until_after(b">", "the comment is not closed with `>`");
            self.out.trivia(COMMENT, TriviaClass::Comment, start);
        } else if rest[1] == b'/' {
            self.pos += 2;
            self.out.token(LT_SLASH, start);
            self.tag(false);
        } else {
            self.pos += 1;
            self.out.token(L_ANGLE, start);
            self.tag(true);
        }
    }

    /// Moves past the next `close`, or to the end of the text with an error.
    fn until_after(&mut self, close: &[u8], message: &str) {
        if let Some(at) = find(self.text, self.pos + 1, close) {
            self.pos = at + close.len();
        } else {
            self.out.error(self.pos, self.text.len(), message);
            self.pos = self.text.len();
        }
    }

    fn comment(&mut self) {
        let start = self.pos;
        let rest = &self.text[start + 4..];
        if rest.starts_with(b">") {
            self.pos += 5;
        } else if rest.starts_with(b"->") {
            self.pos += 6;
        } else {
            self.pos += 2;
            self.until_after(b"-->", "the comment is not closed with `-->`");
        }
        self.out.trivia(COMMENT, TriviaClass::Comment, start);
    }

    /// A tag after its `<` or `</`: the name, attributes and the closing `>` or `/>`.
    fn tag(&mut self, start_tag: bool) {
        let name_start = self.pos;
        while self.pos < self.text.len()
            && !matches!(self.text[self.pos], b'/' | b'>')
            && !is_space(self.text[self.pos])
        {
            self.pos += 1;
        }
        self.out.token(TAG_NAME, name_start);
        let name_end = self.pos;
        loop {
            self.whitespace();
            let start = self.pos;
            match self.text.get(start).copied() {
                None => {
                    self.out.error(start, start, "the tag is not closed with `>`");
                    return;
                }
                Some(b'>') => {
                    self.pos += 1;
                    self.out.token(R_ANGLE, start);
                    break;
                }
                Some(b'/') if self.peek(1) == b'>' => {
                    self.pos += 2;
                    self.out.token(SLASH_R_ANGLE, start);
                    break;
                }
                Some(b'/') => {
                    self.pos += 1;
                    self.out.token(SLASH, start);
                }
                Some(_) => self.attribute(),
            }
        }
        if start_tag {
            let name = self.text[name_start..name_end].to_ascii_lowercase();
            if RAW_TEXT_ELEMENTS.iter().any(|r| r.as_bytes() == name) {
                self.raw_text(&name);
            }
        }
    }

    fn attribute(&mut self) {
        let start = self.pos;
        self.pos += 1;
        while self.pos < self.text.len()
            && !matches!(self.text[self.pos], b'/' | b'>' | b'=')
            && !is_space(self.text[self.pos])
        {
            self.pos += 1;
        }
        self.out.token(ATTR_NAME, start);
        self.whitespace();
        if self.peek(0) != b'=' {
            return;
        }
        self.out.token(EQ, self.pos);
        self.pos += 1;
        self.whitespace();
        let start = self.pos;
        if start >= self.text.len() || self.text[start] == b'>' {
            return;
        }
        let quote = self.text[start];
        if quote == b'"' || quote == b'\'' {
            if let Some(offset) = self.text[start + 1..].iter().position(|&b| b == quote) {
                self.pos = start + 1 + offset + 1;
            } else {
                self.out.error(start, self.text.len(), "the attribute value is not closed");
                self.pos = self.text.len();
            }
        } else {
            while self.pos < self.text.len() && self.text[self.pos] != b'>' && !is_space(self.text[self.pos])
            {
                self.pos += 1;
            }
        }
        self.out.token(ATTR_VALUE, start);
    }

    /// The content of a raw text element up to its end tag, which is lexed next.
    fn raw_text(&mut self, name: &[u8]) {
        let start = self.pos;
        let mut end = self.text.len();
        if name != b"plaintext" {
            let mut at = start;
            while let Some(found) = find(self.text, at, b"</") {
                let after = found + 2;
                let candidate = self.text.get(after..after + name.len());
                let follows = self.text.get(after + name.len()).copied();
                if candidate.is_some_and(|c| c.eq_ignore_ascii_case(name))
                    && follows.is_none_or(|b| is_space(b) || b == b'/' || b == b'>')
                {
                    end = found;
                    break;
                }
                at = after;
            }
        }
        if end > start {
            self.out.token(RAW_TEXT, start);
            self.pos = end;
        }
    }
}
