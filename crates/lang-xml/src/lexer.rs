//! The XML lexer, after the grammar of XML 1.0 (Fifth Edition).
//!
//! One pass over the bytes. Outside tags the lexer reads character data, comments,
//! processing instructions, the document type declaration and CDATA sections; inside a
//! tag it reads names, `=`, quoted values and the closing `>` or `/>`. A byte that starts
//! nothing valid inside a tag becomes an `UNKNOWN` token. Every byte ends up in a token or a
//! trivia piece.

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

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

/// Whether a byte may start a name: a letter, `_`, `:` or any byte of a non-ASCII
/// character, which XML allows in names nearly everywhere.
pub(crate) fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b':' || byte >= 0x80
}

fn is_name(byte: u8) -> bool {
    is_name_start(byte) || byte.is_ascii_digit() || byte == b'-' || byte == b'.'
}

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
            self.content();
        }
        self.out.finish(self.text.len());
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

    fn until_after(&mut self, close: &[u8], message: &str) {
        if let Some(at) = find(self.text, self.pos, close) {
            self.pos = at + close.len();
        } else {
            self.out.error(self.pos, self.text.len(), message);
            self.pos = self.text.len();
        }
    }

    fn content(&mut self) {
        self.whitespace();
        let start = self.pos;
        let Some(&byte) = self.text.get(start) else { return };
        if byte != b'<' {
            let end =
                self.text[start..].iter().position(|&b| b == b'<').map_or(self.text.len(), |e| start + e);
            let mut trimmed = end;
            while trimmed > start && is_space(self.text[trimmed - 1]) {
                trimmed -= 1;
            }
            self.out.token(TEXT, start);
            self.pos = trimmed;
            return;
        }
        let rest = &self.text[start..];
        if rest.starts_with(b"<!--") {
            self.pos += 4;
            self.until_after(b"-->", "the comment is not closed with `-->`");
            self.out.trivia(COMMENT, TriviaClass::Comment, start);
        } else if rest.starts_with(b"<![CDATA[") {
            self.pos += 9;
            self.until_after(b"]]>", "the CDATA section is not closed with `]]>`");
            self.out.token(CDATA, start);
        } else if rest.starts_with(b"<?") {
            self.pos += 2;
            self.until_after(b"?>", "the processing instruction is not closed with `?>`");
            self.out.token(PI, start);
        } else if rest.starts_with(b"<!") {
            self.doctype();
            self.out.token(DOCTYPE, start);
        } else if rest.starts_with(b"</") {
            self.pos += 2;
            self.out.token(LT_SLASH, start);
            self.tag();
        } else {
            self.pos += 1;
            self.out.token(L_ANGLE, start);
            self.tag();
        }
    }

    /// A declaration such as `<!DOCTYPE ...>`, with an internal subset in brackets, which
    /// may hold `>` in its own declarations, quoted values and comments.
    fn doctype(&mut self) {
        self.pos += 2;
        let mut depth = 0u32;
        // Double quotes, single quotes and comments that were found not to close.
        let mut unclosed = [false; 3];
        while self.pos < self.text.len() {
            match self.text[self.pos] {
                b'[' => depth += 1,
                b']' => depth = depth.saturating_sub(1),
                b'>' if depth == 0 => {
                    self.pos += 1;
                    return;
                }
                // What closes nothing once closes nothing later either, so the rest is not
                // searched again for each unclosed quote or comment.
                quote @ (b'"' | b'\'') if !unclosed[usize::from(quote == b'\'')] => {
                    match self.text[self.pos + 1..].iter().position(|&b| b == quote) {
                        Some(end) => self.pos += end + 1,
                        None => unclosed[usize::from(quote == b'\'')] = true,
                    }
                }
                b'<' if !unclosed[2] && self.text[self.pos..].starts_with(b"<!--") => {
                    match find(self.text, self.pos + 4, b"-->") {
                        Some(end) => self.pos = end + 2,
                        None => unclosed[2] = true,
                    }
                }
                _ => {}
            }
            self.pos += 1;
        }
        self.out.error(self.pos, self.pos, "the declaration is not closed with `>`");
    }

    fn tag(&mut self) {
        loop {
            self.whitespace();
            let start = self.pos;
            let Some(&byte) = self.text.get(start) else {
                self.out.error(start, start, "the tag is not closed with `>`");
                return;
            };
            match byte {
                b'>' => {
                    self.pos += 1;
                    self.out.token(R_ANGLE, start);
                    return;
                }
                b'/' if self.text.get(start + 1) == Some(&b'>') => {
                    self.pos += 2;
                    self.out.token(SLASH_R_ANGLE, start);
                    return;
                }
                b'=' => {
                    self.pos += 1;
                    self.out.token(EQ, start);
                }
                b'"' | b'\'' => {
                    if let Some(end) = self.text[start + 1..].iter().position(|&b| b == byte) {
                        self.pos = start + 1 + end + 1;
                    } else {
                        self.out.error(start, self.text.len(), "the attribute value is not closed");
                        self.pos = self.text.len();
                    }
                    self.out.token(STRING, start);
                }
                b'<' => {
                    // A tag left without `>`; the next tag starts here.
                    self.out.error(start, start, "the tag is not closed with `>`");
                    return;
                }
                b if is_name_start(b) => {
                    while self.pos < self.text.len() && is_name(self.text[self.pos]) {
                        self.pos += 1;
                    }
                    self.out.token(NAME, start);
                }
                _ => {
                    self.pos += 1;
                    while self.pos < self.text.len()
                        && !is_space(self.text[self.pos])
                        && !matches!(self.text[self.pos], b'>' | b'/' | b'<' | b'=')
                    {
                        self.pos += 1;
                    }
                    self.out.token(SyntaxKind::UNKNOWN, start);
                }
            }
        }
    }
}
