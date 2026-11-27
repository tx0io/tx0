//! The lexer: translation phases 1 to 3.
//!
//! Line splices, a backslash before a line break, are removed wherever they stand,
//! including inside tokens; as GCC does, whitespace between the backslash and the line
//! break is allowed. Comments become whitespace. A token's location is where its first
//! byte is; a token whose spelling contains splices is interned without them.
//!
//! Trigraphs are replaced before the lexer sees the text, at the same length (see
//! [`replace_trigraphs`](crate::text::replace_trigraphs)), so that every token keeps its
//! offset in the file.
//!
//! Where the dialect has extended identifiers, an identifier may contain universal
//! character names and UTF-8 characters of the ranges C11 allows. Its symbol is that of
//! the spelling GCC prints, the same for every way of writing it, so that macro names,
//! `defined` and pasting see one identifier. Other bytes outside ASCII are tokens of kind
//! `Other`, one per UTF-8 character.

use std::sync::Arc;

use crate::intern::{Interner, sym};
use crate::text::{canonical_identifier, identifier_char, utf8_char};
use crate::token::{Kind, LINE_START, Loc, SPACE, Token, punctuator, small};

/// What the language standard and the options change in lexing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(clippy::struct_excessive_bools, reason = "independent features of the language")]
pub(crate) struct Dialect {
    /// Digit separators and `::`.
    pub(crate) c23: bool,
    /// `<:` and the other digraphs, which C89 lacks.
    pub(crate) digraphs: bool,
    /// `p+` in numbers, which C89 and C94 lack.
    pub(crate) c99: bool,
    /// `//` comments, which C89 and C94 lack outside system headers.
    pub(crate) line_comments: bool,
    /// Universal character names and UTF-8 in identifiers, which GCC allows from C99 on.
    pub(crate) extended: bool,
    /// `$` in identifiers.
    pub(crate) dollars: bool,
}

impl Dialect {
    pub(crate) const ALL: Self =
        Self { c23: true, digraphs: true, c99: true, line_comments: true, extended: true, dollars: true };
}

impl Default for Dialect {
    fn default() -> Self {
        Self::ALL
    }
}

#[derive(Debug)]
pub(crate) struct Lexer {
    text: Arc<[u8]>,
    pos: usize,
    base: u32,
    /// The next token is the first on its line.
    line_start: bool,
    dialect: Dialect,
    peeked: Option<Token>,
    scratch: Vec<u8>,
    /// The text before trigraphs were replaced in `text`, if they were.
    original: Option<Arc<[u8]>>,
}

/// The length of the line splice at `i`, or zero.
#[inline]
fn splice_len(text: &[u8], i: usize) -> usize {
    if text.get(i) != Some(&b'\\') {
        return 0;
    }
    let mut j = i + 1;
    while matches!(text.get(j), Some(b' ' | b'\t')) {
        j += 1;
    }
    match text.get(j) {
        Some(b'\n') => j + 1 - i,
        Some(b'\r') if text.get(j + 1) == Some(&b'\n') => j + 2 - i,
        _ => 0,
    }
}

/// Whether an ASCII byte may continue an identifier.
#[inline]
pub(crate) fn is_ident_ascii(b: u8, dollars: bool) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$' && dollars
}

impl Lexer {
    pub(crate) fn new(text: Arc<[u8]>, base: u32, dialect: Dialect) -> Self {
        // A byte order mark at the start is not part of the text.
        let pos = if text.starts_with(b"\xef\xbb\xbf") { 3 } else { 0 };
        Self { text, pos, base, line_start: true, dialect, peeked: None, scratch: Vec::new(), original: None }
    }

    /// A lexer of `text`, which is `original` with its trigraphs replaced.
    pub(crate) fn with_trigraphs(text: Arc<[u8]>, original: Arc<[u8]>, base: u32, dialect: Dialect) -> Self {
        Self { original: Some(original), ..Self::new(text, base, dialect) }
    }

    pub(crate) fn text(&self) -> &Arc<[u8]> {
        &self.text
    }

    /// Changes the dialect from the next token on, as `#pragma GCC system_header` does.
    pub(crate) fn set_dialect(&mut self, dialect: Dialect) {
        self.dialect = dialect;
        // The token after a directive has been looked at; it is read again.
        if let Some(t) = self.peeked
            && t.kind != Kind::Eof
            && t.flags & LINE_START != 0
        {
            self.rewind(t);
        }
    }

    /// The length of the character at `i` if it may continue an identifier: an ASCII
    /// letter, digit or underscore, `$` where allowed, or a UTF-8 character of an allowed
    /// range where identifiers are extended. Zero otherwise.
    #[inline]
    fn ident_char_len(&self, i: usize) -> usize {
        match self.text.get(i) {
            Some(&b) if b < 0x80 => usize::from(is_ident_ascii(b, self.dialect.dollars)),
            Some(_) if self.dialect.extended => match utf8_char(&self.text, i) {
                Some((c, len)) if identifier_char(c) => len,
                _ => 0,
            },
            _ => 0,
        }
    }

    /// Whether the character at `i`, after splices, continues an identifier, a universal
    /// character name included.
    fn continues_ident(&self, i: usize) -> bool {
        let i = self.skip(i);
        self.ident_char_len(i) > 0 || self.ucn_end(i).is_some()
    }

    /// The position of `i` after any line splices there.
    #[inline]
    fn skip(&self, mut i: usize) -> usize {
        loop {
            let n = splice_len(&self.text, i);
            if n == 0 {
                return i;
            }
            i += n;
        }
    }

    /// The byte at `i` after splices, or 0 at the end, and the position after it.
    #[inline]
    fn at(&self, i: usize) -> (u8, usize) {
        let i = if self.text.get(i) == Some(&b'\\') { self.skip(i) } else { i };
        match self.text.get(i) {
            Some(&b) => (b, i + 1),
            None => (0, i),
        }
    }

    pub(crate) fn peek(&mut self, interner: &mut Interner) -> Token {
        if let Some(t) = self.peeked {
            return t;
        }
        let t = self.lex(interner);
        self.peeked = Some(t);
        t
    }

    pub(crate) fn next(&mut self, interner: &mut Interner) -> Token {
        if let Some(t) = self.peeked.take() {
            return t;
        }
        self.lex(interner)
    }

    /// Goes back to the start of `t`, a token at the start of a line just read.
    pub(crate) fn rewind(&mut self, t: Token) {
        self.pos = (t.loc.0 - self.base) as usize;
        self.line_start = true;
        self.peeked = None;
    }

    /// The tokens up to the end of the current line.
    pub(crate) fn rest_of_line(&mut self, interner: &mut Interner) -> Vec<Token> {
        let mut out = Vec::new();
        loop {
            let t = self.peek(interner);
            if t.kind == Kind::Eof || t.flags & LINE_START != 0 {
                return out;
            }
            out.push(t);
            self.peeked = None;
        }
    }

    /// Discards the rest of the current line.
    pub(crate) fn skip_rest_of_line(&mut self, interner: &mut Interner) {
        if let Some(t) = self.peeked {
            if t.kind == Kind::Eof || t.flags & LINE_START != 0 {
                return;
            }
            self.peeked = None;
        }
        self.skip_line();
        let _ = interner;
    }

    /// A header name `<...>`, if one follows on this line.
    pub(crate) fn header_name(&mut self, interner: &mut Interner) -> Option<Token> {
        if self.peeked.is_some() {
            return None;
        }
        let (save_pos, save_line_start) = (self.pos, self.line_start);
        let space = self.skip_whitespace();
        let start = self.pos;
        let len = self.text.len();
        if self.line_start != save_line_start || start >= len || self.text[start] != b'<' {
            self.pos = save_pos;
            self.line_start = save_line_start;
            return None;
        }
        let mut i = start + 1;
        loop {
            let j = self.skip(i);
            if j >= len || self.text[j] == b'\n' {
                self.pos = save_pos;
                self.line_start = save_line_start;
                return None;
            }
            i = j + 1;
            if self.text[j] == b'>' {
                break;
            }
        }
        self.pos = i;
        let flags = if space { SPACE } else { 0 };
        Some(self.make(Kind::HeaderName, start, i, flags, interner))
    }

    /// Skips whitespace and comments; returns whether there was any. Sets `line_start` at
    /// a line break.
    fn skip_whitespace(&mut self) -> bool {
        let text = &*self.text;
        let mut i = self.pos;
        let mut space = false;
        loop {
            match text.get(i) {
                Some(b' ' | b'\t' | b'\x0c' | b'\x0b') => {
                    i += 1;
                    space = true;
                }
                Some(b'\r') => {
                    // A carriage return alone ends a line, as on old Macs.
                    i += 1;
                    space = true;
                    if text.get(i) != Some(&b'\n') {
                        self.line_start = true;
                    }
                }
                Some(b'\n') => {
                    i += 1;
                    space = true;
                    self.line_start = true;
                }
                Some(b'\\') => {
                    let n = splice_len(text, i);
                    if n == 0 {
                        break;
                    }
                    i += n;
                }
                Some(b'/') => {
                    let (c, after) = self.at(i + 1);
                    if c == b'*' {
                        i = self.block_comment_end(after);
                        space = true;
                    } else if c == b'/' && self.dialect.line_comments {
                        i = self.line_end(after);
                        space = true;
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }
        self.pos = i;
        space
    }

    /// The position after the `*/` that ends a block comment whose body starts at `i`.
    fn block_comment_end(&self, mut i: usize) -> usize {
        let text = &*self.text;
        loop {
            let Some(off) = text[i.min(text.len())..].iter().position(|&b| b == b'*') else {
                return text.len();
            };
            i += off + 1;
            let (c, after) = self.at(i);
            if c == b'/' {
                return after;
            }
        }
    }

    /// The position of the line break that ends the line comment or line starting at `i`,
    /// splices followed.
    fn line_end(&self, mut i: usize) -> usize {
        let text = &*self.text;
        loop {
            let Some(off) = text[i.min(text.len())..].iter().position(|&b| b == b'\n') else {
                return text.len();
            };
            let nl = i + off;
            // A backslash, optionally followed by blanks and a carriage return, splices.
            let mut j = nl;
            while j > i && matches!(text[j - 1], b' ' | b'\t' | b'\r') {
                j -= 1;
            }
            if j > i && text[j - 1] == b'\\' {
                i = nl + 1;
                continue;
            }
            return nl;
        }
    }

    fn make(&mut self, kind: Kind, start: usize, end: usize, flags: u8, interner: &mut Interner) -> Token {
        let raw = &self.text[start..end];
        let special = if kind == Kind::Ident && self.dialect.extended {
            raw.iter().any(|&b| b == b'\\' || b >= 0x80)
        } else {
            raw.contains(&b'\\')
        };
        let sym = if special {
            self.scratch.clear();
            let mut i = start;
            while i < end {
                let n = splice_len(&self.text, i);
                if n > 0 {
                    i += n;
                } else {
                    self.scratch.push(self.text[i]);
                    i += 1;
                }
            }
            if kind == Kind::Ident && self.scratch.iter().any(|&b| b == b'\\' || b >= 0x80) {
                interner.intern(&canonical_identifier(&self.scratch))
            } else {
                interner.intern(&self.scratch)
            }
        } else {
            interner.intern(raw)
        };
        let len = u16::try_from(end - start).unwrap_or(u16::MAX);
        Token { sym, loc: Loc(self.base + small(start)), hide: 0, kind, flags, len }
    }

    fn has_splice(&self, start: usize, end: usize) -> bool {
        (start..end).any(|i| splice_len(&self.text, i) > 0)
    }

    fn lex(&mut self, interner: &mut Interner) -> Token {
        let space = self.skip_whitespace();
        let mut flags = if space { SPACE } else { 0 };
        if self.line_start {
            flags |= LINE_START;
        }
        let start = self.pos;
        if start >= self.text.len() {
            self.line_start = true;
            return Token::eof(Loc(self.base + small(self.text.len())));
        }
        self.line_start = false;
        let (kind, mut end) = self.token_end(self.text[start], start, start + 1);
        let mut start = start;
        if let Some(original) = &self.original {
            // A token covers the whole of a trigraph at either end: the character a
            // trigraph stands for is followed by a splice that holds the rest of it, and the
            // backslash of `??/` comes after that splice.
            if original[end - 1] == b'?' && self.text[end - 1] != b'?' {
                end += 2;
            }
            if self.text[start] == b'\\' && original[start] == b'/' && start >= 2 {
                start -= 2;
            }
        }
        self.pos = end;
        self.make(kind, start, end, flags, interner)
    }

    /// The kind and end of the token whose first byte `b` is at `start`, with `next` the
    /// position after it.
    fn token_end(&self, b: u8, start: usize, next: usize) -> (Kind, usize) {
        match b {
            b'L' | b'U' => {
                let (c, after) = self.at(next);
                if c == b'\'' || c == b'"' {
                    return self.literal(c, after);
                }
                (Kind::Ident, self.ident_end(next))
            }
            b'u' => {
                let (c, after) = self.at(next);
                if c == b'\'' || c == b'"' {
                    return self.literal(c, after);
                }
                if c == b'8' {
                    let (d, after8) = self.at(after);
                    if d == b'\'' || d == b'"' {
                        return self.literal(d, after8);
                    }
                }
                (Kind::Ident, self.ident_end(next))
            }
            b'\'' | b'"' => self.literal(b, next),
            b'0'..=b'9' => (Kind::Number, self.number_end(next)),
            b'.' => {
                let (c, _) = self.at(next);
                if c.is_ascii_digit() { (Kind::Number, self.number_end(next)) } else { self.punct(start) }
            }
            b'\\' => {
                // A universal character name may start an identifier.
                if let Some(end) = self.ucn_end(start) {
                    (Kind::Ident, self.ident_end(end))
                } else {
                    (Kind::Other, next)
                }
            }
            _ if b < 0x80 => {
                if b.is_ascii_alphabetic() || b == b'_' || b == b'$' && self.dialect.dollars {
                    (Kind::Ident, self.ident_end(next))
                } else {
                    self.punct(start)
                }
            }
            _ => match self.ident_char_len(start) {
                0 => (Kind::Other, start + utf8_char(&self.text, start).map_or(1, |(_, len)| len)),
                len => (Kind::Ident, self.ident_end(start + len)),
            },
        }
    }

    /// The end of `\uXXXX` or `\UXXXXXXXX` at `i`, where identifiers are extended.
    #[allow(clippy::many_single_char_names)]
    fn ucn_end(&self, i: usize) -> Option<usize> {
        if !self.dialect.extended {
            return None;
        }
        let (b, mut j) = self.at(i);
        if b != b'\\' {
            return None;
        }
        let (u, after) = self.at(j);
        let digits = match u {
            b'u' => 4,
            b'U' => 8,
            _ => return None,
        };
        j = after;
        for _ in 0..digits {
            let (h, after) = self.at(j);
            if !h.is_ascii_hexdigit() {
                return None;
            }
            j = after;
        }
        Some(j)
    }

    fn ident_end(&self, mut i: usize) -> usize {
        let text = &*self.text;
        let dollars = self.dialect.dollars;
        loop {
            match text.get(i) {
                Some(&b) if b < 0x80 && b != b'\\' => {
                    if !is_ident_ascii(b, dollars) {
                        return i;
                    }
                    i += 1;
                }
                Some(b'\\') => {
                    let n = splice_len(text, i);
                    if n > 0 {
                        if self.continues_ident(i) {
                            i += n;
                            continue;
                        }
                        return i;
                    }
                    match self.ucn_end(i) {
                        Some(end) => i = end,
                        None => return i,
                    }
                }
                Some(_) => match self.ident_char_len(i) {
                    0 => return i,
                    len => i += len,
                },
                None => return i,
            }
        }
    }

    fn number_end(&self, mut i: usize) -> usize {
        loop {
            let (b, next) = self.at(i);
            match b {
                b'e' | b'E' | b'p' | b'P' if self.dialect.c99 || matches!(b, b'e' | b'E') => {
                    let (s, after) = self.at(next);
                    i = if s == b'+' || s == b'-' { after } else { next };
                }
                b'.' => i = next,
                b'\'' if self.dialect.c23 => {
                    if self.continues_ident(next) {
                        i = next;
                    } else {
                        return i;
                    }
                }
                b'\\' => match self.ucn_end(i) {
                    Some(end) => i = end,
                    None => return i,
                },
                _ if b < 0x80 => {
                    if !is_ident_ascii(b, self.dialect.dollars) {
                        return i;
                    }
                    i = next;
                }
                _ => {
                    let at = next - 1;
                    match self.ident_char_len(at) {
                        0 => return i,
                        len => i = at + len,
                    }
                }
            }
        }
    }

    /// A character constant or string literal whose opening quote ended at `i`.
    fn literal(&self, quote: u8, mut i: usize) -> (Kind, usize) {
        let kind = if quote == b'"' { Kind::String } else { Kind::Char };
        let len = self.text.len();
        loop {
            let j = self.skip(i);
            if j >= len {
                return (Kind::Other, j);
            }
            match self.text[j] {
                b'\n' => return (Kind::Other, j),
                b'\\' => {
                    let k = self.skip(j + 1);
                    if k >= len || self.text[k] == b'\n' {
                        return (Kind::Other, k);
                    }
                    i = k + 1;
                }
                b if b == quote => return (kind, j + 1),
                _ => i = j + 1,
            }
        }
    }

    fn punct(&self, start: usize) -> (Kind, usize) {
        let mut buf = [0u8; 4];
        let mut ends = [0usize; 4];
        let mut i = start;
        let mut n = 0;
        while n < 4 {
            let j = self.skip(i);
            if j >= self.text.len() {
                break;
            }
            buf[n] = self.text[j];
            ends[n] = j + 1;
            i = j + 1;
            n += 1;
        }
        match punctuator(&buf[..n], self.dialect.c23, self.dialect.digraphs) {
            Some((len, kind)) => (kind, ends[len - 1]),
            None => (Kind::Other, start + 1),
        }
    }

    /// Discards everything up to and including the next line break, comments and literals
    /// followed so that a line break inside them does not count.
    pub(crate) fn skip_line(&mut self) {
        self.peeked = None;
        let text = &*self.text;
        let mut i = self.pos;
        while i < text.len() {
            match text[i] {
                b'\n' => {
                    self.pos = i + 1;
                    self.line_start = true;
                    return;
                }
                b'\\' => {
                    let n = splice_len(text, i);
                    i += n.max(1);
                }
                b'/' => {
                    let (c, after) = self.at(i + 1);
                    if c == b'*' {
                        i = self.block_comment_end(after);
                    } else if c == b'/' && self.dialect.line_comments {
                        i = self.line_end(after);
                    } else {
                        i += 1;
                    }
                }
                q @ (b'"' | b'\'') => {
                    let (_, end) = self.literal(q, i + 1);
                    i = end.max(i + 1);
                }
                _ => i += 1,
            }
        }
        self.pos = text.len();
        self.line_start = true;
    }

    /// Moves to the next line that starts with `#` or `%:`, ready to lex it. Returns false
    /// at the end of the file.
    pub(crate) fn next_directive_line(&mut self) -> bool {
        if let Some(t) = self.peeked.take() {
            if t.kind == Kind::Eof {
                return false;
            }
            if t.flags & LINE_START != 0 {
                self.pos = (t.loc.0 - self.base) as usize;
            } else {
                self.skip_line();
            }
        }
        loop {
            let text = &*self.text;
            let mut i = self.pos;
            loop {
                match text.get(i) {
                    Some(b' ' | b'\t' | b'\x0c' | b'\x0b' | b'\r') => i += 1,
                    Some(b'\\') if splice_len(text, i) > 0 => i += splice_len(text, i),
                    Some(b'/') => {
                        let (c, after) = self.at(i + 1);
                        if c == b'*' {
                            i = self.block_comment_end(after);
                        } else {
                            break;
                        }
                    }
                    _ => break,
                }
            }
            if i >= text.len() {
                self.pos = text.len();
                return false;
            }
            let (b, next) = self.at(i);
            if b == b'#' || b == b'%' && self.at(next).0 == b':' {
                self.pos = i;
                self.line_start = true;
                return true;
            }
            self.pos = i;
            self.skip_line();
        }
    }

    /// The identifier at the start of the current directive line after `#`, without
    /// interning: used while skipping groups. Leaves the position after it.
    #[allow(clippy::many_single_char_names)]
    pub(crate) fn directive_name(&mut self) -> &[u8] {
        // The `#` or `%:`.
        let (b, mut i) = self.at(self.pos);
        if b == b'%' {
            i = self.at(i).1;
        }
        self.pos = i;
        self.line_start = false;
        self.skip_whitespace();
        if self.line_start {
            return &[];
        }
        let start = self.pos;
        let (c, _) = self.at(start);
        if !(c.is_ascii_alphabetic() || c == b'_') {
            return &[];
        }
        let end = self.ident_end(start);
        self.pos = end;
        if self.has_splice(start, end) {
            // Rare: a directive name split by splices.
            self.scratch.clear();
            let mut j = start;
            while j < end {
                let n = splice_len(&self.text, j);
                if n > 0 {
                    j += n;
                } else {
                    self.scratch.push(self.text[j]);
                    j += 1;
                }
            }
            return &self.scratch;
        }
        &self.text[start..end]
    }
}

/// Lexes `text` as a whole into tokens with locations from `base`. Used for the results
/// of `##`, `_Pragma` and for tests.
pub(crate) fn lex_all(text: &[u8], base: u32, dialect: Dialect, interner: &mut Interner) -> Vec<Token> {
    let mut lexer = Lexer::new(Arc::from(text), base, dialect);
    let mut out = Vec::new();
    loop {
        let t = lexer.next(interner);
        if t.kind == Kind::Eof {
            return out;
        }
        out.push(t);
    }
}

/// Whether `text` is exactly one token, and which: used by `##`.
pub(crate) fn single_token(
    text: &[u8],
    dialect: Dialect,
    interner: &mut Interner,
) -> Option<(Kind, crate::Sym)> {
    let mut lexer = Lexer::new(Arc::from(text), 0, dialect);
    let first = lexer.next(interner);
    if first.kind == Kind::Eof || first.flags & SPACE != 0 {
        return None;
    }
    let second = lexer.next(interner);
    if second.kind != Kind::Eof || lexer.pos != text.len() || second.flags & SPACE != 0 {
        return None;
    }
    // A comment start pasted together is not a token.
    if text.starts_with(b"//") || text.starts_with(b"/*") {
        return None;
    }
    let _ = sym::EMPTY;
    Some((first.kind, first.sym))
}

/// `raw` without its line splices.
pub(crate) fn without_splices(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let n = splice_len(raw, i);
        if n > 0 {
            i += n;
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
    out
}

/// The length in the file of the token at `offset`, line splices included.
pub(crate) fn raw_len(text: &Arc<[u8]>, offset: usize) -> u32 {
    let mut lexer = Lexer::new(text.clone(), 0, Dialect::ALL);
    lexer.pos = offset;
    lexer.line_start = false;
    let mut interner = Interner::new();
    let t = lexer.lex(&mut interner);
    small(lexer.pos - t.loc.0 as usize)
}

/// The kind and raw byte range of each token of `text`.
pub(crate) fn tokens_with_ranges(text: &[u8]) -> Vec<(Kind, std::ops::Range<usize>)> {
    let mut interner = Interner::new();
    let mut lexer = Lexer::new(Arc::from(text), 0, Dialect::ALL);
    let mut out = Vec::new();
    loop {
        let t = lexer.lex(&mut interner);
        if t.kind == Kind::Eof {
            return out;
        }
        out.push((t.kind, t.loc.0 as usize..lexer.pos));
    }
}
