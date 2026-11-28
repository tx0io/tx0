//! The lexer, after "Lexical structure" in the Rust reference.
//!
//! The lexer reads the text in one pass. Every byte ends up in a token or a trivia piece.
//! Malformed literals keep their extent and get an error, and bytes that start no token
//! become `UNKNOWN` tokens.
//!
//! `>` is always a token of its own, so that the parser can close nested generic argument
//! lists; it joins touching `>` and `=` into operators. A number right after `.` is lexed
//! as an integer, so that `t.0.1` is two field accesses and not a float. Beside the tokens,
//! the lexer records which tokens follow the previous one without trivia and where each
//! bracket is closed.

use tx0_syntax::{Lexed, SyntaxKind, TriviaClass};

use crate::kind::*;

/// The token follows the previous one without trivia between them.
pub(crate) const JOINED: u8 = 1;

/// What the parser needs to know about the tokens beyond what the tree holds. Indices are
/// token indices, EOF included.
#[derive(Debug, Default)]
pub(crate) struct Tokens {
    pub(crate) kinds: Vec<SyntaxKind>,
    pub(crate) flags: Vec<u8>,
    /// For a `(`, `[` or `{`, the index of the bracket that closes it; `u32::MAX` for other
    /// tokens and where there is no closer.
    pub(crate) closers: Vec<u32>,
    /// Where each token starts.
    pub(crate) starts: Vec<u32>,
    /// Whether some bracket is closed by a bracket of another kind or not at all. Valid
    /// programs are always balanced.
    pub(crate) unbalanced: bool,
}

/// Lexes `text` into tokens and trivia, for tests and tools that need only the tokens.
#[must_use]
pub fn lex(text: &[u8]) -> Lexed {
    lex_with_tokens(text).0
}

pub(crate) fn lex_with_tokens(text: &[u8]) -> (Lexed, Tokens) {
    let mut lexer = Lexer {
        src: text,
        pos: 0,
        out: Lexed::new(text),
        tokens: Tokens::default(),
        brackets: Vec::new(),
        trivia_mark: 0,
    };
    let estimate = text.len() / 4 + 16;
    lexer.tokens.kinds.reserve(estimate);
    lexer.tokens.flags.reserve(estimate);
    lexer.tokens.closers.reserve(estimate);
    lexer.tokens.starts.reserve(estimate);
    lexer.run();
    (lexer.out, lexer.tokens)
}

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    out: Lexed,
    tokens: Tokens,
    /// Indices of the open `(`, `[` and `{`.
    brackets: Vec<u32>,
    /// Number of trivia pieces when the last token was pushed.
    trivia_mark: usize,
}

impl Lexer<'_> {
    fn run(&mut self) {
        self.start_of_file();
        loop {
            self.trivia();
            if self.pos >= self.src.len() {
                break;
            }
            let start = self.pos;
            let kind = self.token();
            self.push(kind, start);
        }
        self.tokens.unbalanced |= !self.brackets.is_empty();
        let joined = !self.tokens.kinds.is_empty() && self.out.trivia_pieces().len() == self.trivia_mark;
        self.out.finish(self.src.len());
        self.tokens.kinds.push(SyntaxKind::EOF);
        self.tokens.flags.push(if joined { JOINED } else { 0 });
        self.tokens.closers.push(u32::MAX);
        self.tokens.starts.push(offset(self.src.len()));
    }

    /// A byte order mark and a shebang line are trivia of the first token. `#![` starts an
    /// inner attribute, not a shebang.
    fn start_of_file(&mut self) {
        if self.src.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        let rest = &self.src[self.pos..];
        if rest.starts_with(b"#!") {
            let after = rest[2..].iter().find(|b| !b.is_ascii_whitespace());
            if after != Some(&b'[') {
                let start = self.pos;
                self.pos = line_end(self.src, start);
                self.out.trivia(SHEBANG, TriviaClass::Comment, start);
            }
        }
    }

    fn push(&mut self, kind: SyntaxKind, start: usize) {
        let mut flags = 0;
        if !self.tokens.kinds.is_empty() && self.out.trivia_pieces().len() == self.trivia_mark {
            flags |= JOINED;
        }
        self.out.token(kind, start);
        self.trivia_mark = self.out.trivia_pieces().len();
        let index = self.next_index();
        self.tokens.kinds.push(kind);
        self.tokens.flags.push(flags);
        self.tokens.closers.push(u32::MAX);
        self.tokens.starts.push(offset(start));
        self.match_brackets(kind, index);
    }

    /// Index of the token about to be pushed.
    #[allow(clippy::cast_possible_truncation)]
    fn next_index(&self) -> u32 {
        // Lexed limits the text, and with it the number of tokens, to 32 bits.
        self.tokens.kinds.len() as u32
    }

    fn match_brackets(&mut self, kind: SyntaxKind, index: u32) {
        let open = match kind {
            L_PAREN | L_BRACK | L_BRACE => {
                self.brackets.push(index);
                return;
            }
            R_PAREN => L_PAREN,
            R_BRACK => L_BRACK,
            R_BRACE => L_BRACE,
            _ => return,
        };
        let kinds = &self.tokens.kinds;
        let matches = |at: &u32| kinds[*at as usize] == open;
        // One unclosed bracket of another kind is skipped, as in `f(a[0)`.
        let depth = self.brackets.len();
        let found = match self.brackets.last() {
            Some(top) if matches(top) => Some(depth - 1),
            Some(_) if depth >= 2 && matches(&self.brackets[depth - 2]) => Some(depth - 2),
            _ => None,
        };
        let Some(at) = found else {
            self.tokens.unbalanced = true;
            return;
        };
        if at != depth - 1 {
            self.tokens.unbalanced = true;
        }
        let opener = self.brackets[at];
        self.brackets.truncate(at);
        self.tokens.closers[opener as usize] = index;
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.src.get(self.pos + ahead).copied().unwrap_or(0)
    }

    fn error(&mut self, start: usize, end: usize, message: &str) {
        self.out.error(start, end, message);
    }

    /// Lexes trivia up to the next token.
    fn trivia(&mut self) {
        while let Some(&byte) = self.src.get(self.pos) {
            let start = self.pos;
            match byte {
                b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c => {
                    self.pos = self.whitespace_end(start);
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                }
                b'/' if self.peek(1) == b'/' => {
                    self.pos = line_end(self.src, start);
                    let text = &self.src[start..self.pos];
                    let doc =
                        (text.starts_with(b"///") && !text.starts_with(b"////")) || text.starts_with(b"//!");
                    let kind = if doc { DOC_COMMENT } else { LINE_COMMENT };
                    self.out.trivia(kind, TriviaClass::Comment, start);
                }
                b'/' if self.peek(1) == b'*' => {
                    let rest = &self.src[start..];
                    let doc = (rest.starts_with(b"/**")
                        && !rest.starts_with(b"/***")
                        && !rest.starts_with(b"/**/"))
                        || rest.starts_with(b"/*!");
                    if let Some(end) = block_comment_end(self.src, start + 2) {
                        self.pos = end;
                    } else {
                        self.pos = self.src.len();
                        self.error(start, self.pos, "unclosed comment");
                    }
                    let kind = if doc { DOC_COMMENT } else { BLOCK_COMMENT };
                    self.out.trivia(kind, TriviaClass::Comment, start);
                }
                0x80.. if unicode_whitespace(&self.src[start..]) > 0 => {
                    self.pos = self.whitespace_end(start);
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                }
                _ => break,
            }
        }
    }

    /// The end of a run of whitespace, ASCII or not, from `start`.
    fn whitespace_end(&self, start: usize) -> usize {
        let mut at = start;
        while let Some(&byte) = self.src.get(at) {
            match byte {
                b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c => at += 1,
                0x80.. => match unicode_whitespace(&self.src[at..]) {
                    0 => break,
                    len => at += len,
                },
                _ => break,
            }
        }
        at
    }

    /// Lexes one significant token and returns its kind.
    fn token(&mut self) -> SyntaxKind {
        let start = self.pos;
        let byte = self.src[start];
        let next = self.peek(1);
        let (kind, len) = match byte {
            b'r' if next == b'"' || (next == b'#' && matches!(self.peek(2), b'"' | b'#')) => {
                return self.raw_string(start, 1, RAW_STRING);
            }
            b'r' if next == b'#' && self.peek(2) != 0 && starts_identifier(&self.src[start + 2..]) => {
                self.pos = start + 2;
                return self.identifier(start, true);
            }
            b'b' if next == b'"' => return self.quoted(start, 2, b'"', BYTE_STRING),
            b'b' if next == b'\'' => return self.quoted(start, 2, b'\'', BYTE),
            b'b' if next == b'r' && matches!(self.peek(2), b'"' | b'#') => {
                return self.raw_string(start, 2, RAW_BYTE_STRING);
            }
            b'c' if next == b'"' => return self.quoted(start, 2, b'"', C_STRING),
            b'c' if next == b'r' && matches!(self.peek(2), b'"' | b'#') => {
                return self.raw_string(start, 2, RAW_C_STRING);
            }
            b'_' if !continues_identifier(&self.src[start + 1..]) => (UNDERSCORE, 1),
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                self.pos = start + 1;
                return self.identifier(start, false);
            }
            0x80.. => return self.non_ascii(start),
            b'0'..=b'9' => return self.number(start),
            b'"' => return self.quoted(start, 1, b'"', STRING),
            b'\'' => return self.quote(start),
            b'(' => (L_PAREN, 1),
            b')' => (R_PAREN, 1),
            b'{' => (L_BRACE, 1),
            b'}' => (R_BRACE, 1),
            b'[' => (L_BRACK, 1),
            b']' => (R_BRACK, 1),
            b';' => (SEMICOLON, 1),
            b',' => (COMMA, 1),
            b'@' => (AT, 1),
            b'#' => (POUND, 1),
            b'~' => (TILDE, 1),
            b'?' => (QUESTION, 1),
            b'$' => (DOLLAR, 1),
            b'.' if next == b'.' && self.peek(2) == b'.' => (DOT3, 3),
            b'.' if next == b'.' && self.peek(2) == b'=' => (DOT2_EQ, 3),
            b'.' if next == b'.' => (DOT2, 2),
            b'.' => (DOT, 1),
            b':' if next == b':' => (COLON2, 2),
            b':' => (COLON, 1),
            b'=' if next == b'=' => (EQ2, 2),
            b'=' if next == b'>' => (FAT_ARROW, 2),
            b'=' => (EQ, 1),
            b'>' => (GT, 1),
            b'<' if next == b'<' && self.peek(2) == b'=' => (SHL_EQ, 3),
            b'<' if next == b'<' => (SHL, 2),
            b'<' if next == b'=' => (LT_EQ, 2),
            b'<' => (LT, 1),
            b'!' if next == b'=' => (NEQ, 2),
            b'!' => (BANG, 1),
            b'&' if next == b'&' => (AMP2, 2),
            b'&' if next == b'=' => (AMP_EQ, 2),
            b'&' => (AMP, 1),
            b'|' if next == b'|' => (PIPE2, 2),
            b'|' if next == b'=' => (PIPE_EQ, 2),
            b'|' => (PIPE, 1),
            b'+' if next == b'=' => (PLUS_EQ, 2),
            b'+' => (PLUS, 1),
            b'-' if next == b'=' => (MINUS_EQ, 2),
            b'-' if next == b'>' => (THIN_ARROW, 2),
            b'-' => (MINUS, 1),
            b'*' if next == b'=' => (STAR_EQ, 2),
            b'*' => (STAR, 1),
            b'/' if next == b'=' => (SLASH_EQ, 2),
            b'/' => (SLASH, 1),
            b'^' if next == b'=' => (CARET_EQ, 2),
            b'^' => (CARET, 1),
            b'%' if next == b'=' => (PERCENT_EQ, 2),
            b'%' => (PERCENT, 1),
            _ => {
                self.error(start, start + 1, "unknown character");
                (SyntaxKind::UNKNOWN, 1)
            }
        };
        self.pos = start + len;
        kind
    }

    /// An identifier or keyword whose first character was consumed; `raw` for `r#name`,
    /// whose prefix was.
    fn identifier(&mut self, start: usize, raw: bool) -> SyntaxKind {
        let mut ascii = true;
        while let Some(&byte) = self.src.get(self.pos) {
            if byte < 0x80 {
                if !(byte.is_ascii_alphanumeric() || byte == b'_') {
                    break;
                }
                self.pos += 1;
            } else if let Some((c, len)) = decode(self.src, self.pos)
                && is_continue(c)
            {
                ascii = false;
                self.pos += len;
            } else {
                break;
            }
        }
        if raw || !ascii {
            return IDENT;
        }
        keyword(&self.src[start..self.pos]).unwrap_or(IDENT)
    }

    /// A token starting with a byte outside ASCII: an identifier, or an unknown character.
    fn non_ascii(&mut self, start: usize) -> SyntaxKind {
        match decode(self.src, start) {
            Some((c, len)) if is_start(c) => {
                self.pos = start + len;
                self.identifier(start, false)
            }
            Some((_, len)) => {
                self.pos = start + len;
                self.error(start, self.pos, "unknown character");
                SyntaxKind::UNKNOWN
            }
            None => {
                self.pos = start + 1;
                while self.pos < self.src.len() && self.src[self.pos] & 0xc0 == 0x80 {
                    self.pos += 1;
                }
                self.error(start, self.pos, "invalid UTF-8");
                SyntaxKind::UNKNOWN
            }
        }
    }

    /// A literal between quotes with escapes, after a prefix of `prefix` bytes that ends
    /// with the opening quote, and its suffix.
    fn quoted(&mut self, start: usize, prefix: usize, quote: u8, kind: SyntaxKind) -> SyntaxKind {
        let mut at = start + prefix;
        let closed = loop {
            let Some(&byte) = self.src.get(at) else { break false };
            match byte {
                b'\\' => at += 2,
                b'\n' if quote == b'\'' => break false,
                _ if byte == quote => {
                    at += 1;
                    break true;
                }
                _ => at += 1,
            }
        };
        self.pos = at.min(self.src.len());
        if closed {
            self.suffix();
        } else {
            let what = if quote == b'"' { "unclosed string literal" } else { "unclosed character literal" };
            self.error(start, self.pos, what);
        }
        kind
    }

    /// A raw string: `r`, `br` or `cr` (`prefix` bytes), hashes, a quote, text up to a
    /// quote with as many hashes, and a suffix.
    fn raw_string(&mut self, start: usize, prefix: usize, kind: SyntaxKind) -> SyntaxKind {
        let mut at = start + prefix;
        let hashes = self.src[at..].iter().take_while(|&&b| b == b'#').count();
        at += hashes;
        if self.src.get(at) != Some(&b'"') {
            self.pos = at;
            self.error(start, at, "a raw string needs a quote after its hashes");
            return kind;
        }
        at += 1;
        loop {
            let Some(offset) = self.src[at..].iter().position(|&b| b == b'"') else {
                self.pos = self.src.len();
                self.error(start, self.pos, "unclosed raw string literal");
                return kind;
            };
            at += offset + 1;
            let closing = self.src[at..].iter().take(hashes).take_while(|&&b| b == b'#').count();
            if closing == hashes {
                self.pos = at + hashes;
                self.suffix();
                return kind;
            }
        }
    }

    /// After `'`: a character literal, a lifetime or a label.
    fn quote(&mut self, start: usize) -> SyntaxKind {
        let after = start + 1;
        match self.src.get(after) {
            Some(b'\\') => return self.quoted(start, 1, b'\'', CHAR),
            Some(_) => {}
            None => {
                self.pos = after;
                self.error(start, after, "unclosed character literal");
                return CHAR;
            }
        }
        let (c, len) = decode(self.src, after).unwrap_or(('\u{fffd}', 1));
        if self.src.get(after + len) == Some(&b'\'') {
            self.pos = after + len + 1;
            self.suffix();
            return CHAR;
        }
        let raw =
            c == 'r' && self.src.get(after + 1) == Some(&b'#') && starts_identifier(&self.src[after + 2..]);
        if is_start(c) || c == '_' || raw {
            self.pos = after + if raw { 3 } else { len };
            self.identifier(start, true);
            if self.src.get(self.pos) == Some(&b'\'') {
                self.pos += 1;
                self.error(start, self.pos, "a character literal holds one character");
                return CHAR;
            }
            return LIFETIME;
        }
        self.quoted(start, 1, b'\'', CHAR)
    }

    /// A number literal with its suffix.
    fn number(&mut self, start: usize) -> SyntaxKind {
        let after_dot =
            self.tokens.kinds.last() == Some(&DOT) && self.out.trivia_pieces().len() == self.trivia_mark;
        let base = match (self.src[start], self.peek(1)) {
            (b'0', b'x' | b'X') => 16,
            (b'0', b'o') => 8,
            (b'0', b'b') => 2,
            _ => 10,
        };
        if base != 10 {
            self.pos = start + 2;
            let digits = self.digits(u8::is_ascii_hexdigit);
            if digits == 0 {
                self.error(start, self.pos, "a number needs digits after its base");
            }
            self.suffix();
            return INT;
        }
        self.pos = start;
        self.digits(u8::is_ascii_digit);
        if after_dot {
            return INT;
        }
        let mut float = false;
        if self.peek(0) == b'.' {
            let next = self.peek(1);
            if next.is_ascii_digit() {
                self.pos += 1;
                self.digits(u8::is_ascii_digit);
                float = true;
            } else if next != b'.' && !starts_identifier(&self.src[self.pos + 1..]) {
                self.pos += 1;
                return FLOAT;
            }
        }
        if matches!(self.peek(0), b'e' | b'E') {
            let sign = usize::from(matches!(self.peek(1), b'+' | b'-'));
            let digit = self.src[self.pos + 1 + sign..].iter().find(|&&b| b != b'_');
            if digit.is_some_and(u8::is_ascii_digit) {
                self.pos += 1 + sign;
                self.digits(u8::is_ascii_digit);
                float = true;
            }
        }
        self.suffix();
        if float { FLOAT } else { INT }
    }

    /// Digits and underscores; returns the number of digits.
    fn digits(&mut self, digit: impl Fn(&u8) -> bool) -> usize {
        let mut count = 0;
        while let Some(byte) = self.src.get(self.pos) {
            if digit(byte) {
                count += 1;
            } else if *byte != b'_' {
                break;
            }
            self.pos += 1;
        }
        count
    }

    /// The suffix of a literal, such as `u8` in `1u8`: an identifier written right after it.
    fn suffix(&mut self) {
        if starts_identifier(&self.src[self.pos..]) {
            let start = self.pos;
            self.pos += decode(self.src, start).map_or(1, |(_, len)| len);
            self.identifier(start, true);
        }
    }
}

/// An offset into the text, which [`Lexed::new`] limited to 32 bits.
#[allow(clippy::cast_possible_truncation)]
fn offset(value: usize) -> u32 {
    value as u32
}

/// The end of a line, before its line break.
fn line_end(text: &[u8], from: usize) -> usize {
    text[from..].iter().position(|&b| b == b'\n').map_or(text.len(), |at| from + at)
}

/// The end of a block comment whose `/*` ends before `from`, counting nested comments, or
/// `None` if it is not closed.
fn block_comment_end(text: &[u8], from: usize) -> Option<usize> {
    let mut depth = 1usize;
    let mut at = from;
    while at + 1 < text.len() {
        match (text[at], text[at + 1]) {
            (b'*', b'/') => {
                depth -= 1;
                at += 2;
                if depth == 0 {
                    return Some(at);
                }
            }
            (b'/', b'*') => {
                depth += 1;
                at += 2;
            }
            _ => at += 1,
        }
    }
    None
}

/// Decodes the UTF-8 character at `at`, with its length.
fn decode(text: &[u8], at: usize) -> Option<(char, usize)> {
    let first = *text.get(at)?;
    let len = match first {
        0x00..=0x7f => 1,
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return None,
    };
    let bytes = text.get(at..at + len)?;
    let c = std::str::from_utf8(bytes).ok()?.chars().next()?;
    Some((c, len))
}

/// Whether a character can start an identifier. Unicode's `XID_Start` is approximated by
/// the alphabetic property, which differs from it only in rare characters.
fn is_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

/// Whether a character can continue an identifier, approximating `XID_Continue`.
fn is_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || matches!(c, '\u{300}'..='\u{36f}' | '\u{200c}' | '\u{200d}')
}

fn starts_identifier(text: &[u8]) -> bool {
    match text.first() {
        Some(b) if b.is_ascii_alphabetic() || *b == b'_' => true,
        Some(b) if *b >= 0x80 => decode(text, 0).is_some_and(|(c, _)| is_start(c)),
        _ => false,
    }
}

fn continues_identifier(text: &[u8]) -> bool {
    match text.first() {
        Some(b) if b.is_ascii_alphanumeric() || *b == b'_' => true,
        Some(b) if *b >= 0x80 => decode(text, 0).is_some_and(|(c, _)| is_continue(c)),
        _ => false,
    }
}

/// The length of the non-ASCII whitespace character at the start of `text`, or zero: next
/// line, the left-to-right and right-to-left marks, and the line and paragraph separators.
fn unicode_whitespace(text: &[u8]) -> usize {
    match decode(text, 0) {
        Some(('\u{85}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}', len)) => len,
        _ => 0,
    }
}
