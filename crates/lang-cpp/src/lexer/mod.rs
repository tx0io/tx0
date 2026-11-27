//! The lexer, after the lexical grammar and translation phases 1 to 3 of C++23, with the
//! GNU additions. It is the lexer of C with what C++ adds: raw string literals, suffixes
//! of user-defined literals after strings and characters, `::`, `.*`, `->*` and `<=>`,
//! the alternative tokens such as `and` and `not_eq`, and the rule that `<::` is `<` and
//! `::` unless a `:` or `>` follows. `>` is always lexed alone, or as `>=`: the parser
//! joins `>` `>` into a shift where it is one, so that `>>` can also close two lists of
//! template arguments.
//!
//! The lexer works in two passes. The first splits the text into pieces, tokens and
//! trivia, recognizes preprocessor directives and follows the conditional groups. Each
//! group is decided when it ends (see [`conditions`]). The second pass writes the pieces
//! into the tree's arrays, with each branch that is not read as one piece of `INACTIVE`
//! trivia, and drops the errors found inside such branches.
//!
//! A directive starts with `#` as the first token of a line and runs to the end of the
//! line; a backslash before the line break continues it, and comments inside it do not
//! end it. Its tokens are significant tokens of the tree, flagged so that the grammar
//! does not see them; the parser turns them into directive nodes wherever they stand.
//! After `#include`, `#include_next`, `#import` and `#embed`, and after `__has_include(`
//! and `__has_embed(`, `<...>` is a header name.
//!
//! A backslash and a line break between tokens are trivia. Inside a token, where C would
//! splice the lines first, they split the token; only string and character literals and
//! line comments, which commonly contain them, read on across them. Bytes from 0x80 on
//! are parts of identifiers, as UTF-8 identifiers are, so any text gives tokens. Numbers
//! are preprocessing numbers: a digit, or a dot and a digit, and then letters, digits,
//! dots, digit separators and signs after an exponent letter. A raw string runs from its
//! `R"delim(` to the first `)delim"`, across lines and backslashes alike.

mod conditions;

use tx0_syntax::{Lexed, SyntaxKind, TriviaClass};

use self::conditions::{Conditional, Tracker};
use crate::kind::*;

/// Flags of a token of the tree: it belongs to a directive.
pub(crate) const DIRECTIVE: u8 = 1;
/// Flags of a token of the tree: it is the `#` that starts a directive.
pub(crate) const DIRECTIVE_START: u8 = 2;
/// Flags of a token of the tree: it follows the previous token without trivia.
pub(crate) const JOINED: u8 = 4;

/// Flags of a grammar token: a line break, or a directive, lies between it and the
/// previous grammar token.
pub(crate) const NEWLINE_BEFORE: u8 = 1;
/// Flags of a grammar token: it starts at the first column.
pub(crate) const LINE_START: u8 = 2;

/// What the parser needs beyond the tree's arrays.
///
/// The grammar sees only the significant tokens outside directives, the grammar tokens.
/// They are numbered in order, EOF included, and the fields below other than `flags` are
/// indexed by that number.
#[derive(Debug, Default)]
pub(crate) struct Tokens {
    /// For every token of the tree, EOF included: [`DIRECTIVE`], [`DIRECTIVE_START`] and
    /// [`JOINED`].
    pub(crate) flags: Vec<u8>,
    /// The index in the tree of each grammar token.
    pub(crate) view: Vec<u32>,
    pub(crate) kinds: Vec<SyntaxKind>,
    /// [`NEWLINE_BEFORE`] and [`LINE_START`].
    pub(crate) line_flags: Vec<u8>,
    /// Byte offsets where each grammar token starts and ends.
    pub(crate) starts: Vec<u32>,
    pub(crate) ends: Vec<u32>,
    /// For a `(`, `[` or `{`, the grammar token that closes it; `u32::MAX` for other
    /// tokens and where there is no closer.
    pub(crate) closers: Vec<u32>,
    /// Whether some bracket is closed by one of another kind or not at all. Valid programs
    /// are always balanced.
    pub(crate) unbalanced: bool,
}

/// Lexes `text`.
pub(crate) fn lex(text: &[u8]) -> (Lexed, Tokens) {
    let mut lexer = Lexer {
        text,
        pos: 0,
        pieces: Vec::with_capacity(text.len() / 3 + 16),
        errors: Vec::new(),
        line_has_token: false,
        directive: None,
        conditions: Tracker::default(),
    };
    lexer.run();
    write(text, lexer)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Token,
    Whitespace,
    Comment,
}

/// A token or a trivia piece of the first pass. It ends where the next one starts.
#[derive(Clone, Copy, Debug)]
struct Piece {
    kind: SyntaxKind,
    start: u32,
    class: Class,
    flags: u8,
}

/// The kinds of directives the lexer has to tell apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Before the name has been read.
    Unnamed,
    /// `#include`, `#include_next`, `#import` and `#embed`, after which a header name may
    /// follow.
    Include,
    Conditional(Conditional),
    /// `#error` and `#warning`, whose text need not consist of valid tokens.
    Message,
    /// Other directives the lexer knows.
    Named,
    /// Unknown directives, whose text need not consist of valid tokens.
    Other,
}

#[derive(Debug)]
struct Directive {
    /// The piece of the `#`.
    hash: u32,
    /// The piece of the name, once read.
    name: u32,
    kind: Kind,
    /// The next token may be a header name.
    header: bool,
    /// Progress through `__has_include (`: 1 after the name, 2 after the parenthesis.
    has_include: u8,
}

struct Lexer<'a> {
    text: &'a [u8],
    pos: usize,
    pieces: Vec<Piece>,
    /// Errors of the first pass: start, end and message.
    errors: Vec<(u32, u32, &'static str)>,
    /// Whether a token has been seen since the last line break outside comments.
    line_has_token: bool,
    directive: Option<Directive>,
    conditions: Tracker,
}

impl Lexer<'_> {
    fn run(&mut self) {
        if self.text.starts_with("\u{feff}".as_bytes()) {
            self.push(WHITESPACE, Class::Whitespace, 0, 0);
            self.pos = 3;
        }
        while self.pos < self.text.len() {
            let start = self.pos;
            match self.text[start] {
                b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c => self.whitespace(),
                b'/' if self.byte(1) == b'/' => {
                    self.line_comment();
                    self.push(LINE_COMMENT, Class::Comment, start, 0);
                }
                b'/' if self.byte(1) == b'*' => {
                    self.block_comment();
                    self.push(BLOCK_COMMENT, Class::Comment, start, 0);
                }
                b'\\' if continuation(self.text, start).is_some() => {
                    self.pos = continuation(self.text, start).expect("checked above");
                    self.push(LINE_CONTINUATION, Class::Whitespace, start, 0);
                }
                _ => self.token(),
            }
        }
        self.end_directive();
        self.conditions.finish(offset(self.pieces.len()));
    }

    /// The byte `n` places after the current one, or zero past the end.
    fn byte(&self, n: usize) -> u8 {
        self.text.get(self.pos + n).copied().unwrap_or(0)
    }

    fn push(&mut self, kind: SyntaxKind, class: Class, start: usize, flags: u8) {
        self.pieces.push(Piece { kind, start: offset(start), class, flags });
    }

    fn error(&mut self, start: usize, end: usize, message: &'static str) {
        self.errors.push((offset(start), offset(end), message));
    }

    fn whitespace(&mut self) {
        let start = self.pos;
        let len = self.text[start..]
            .iter()
            .position(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
            .unwrap_or(self.text.len() - start);
        if self.text[start..start + len].contains(&b'\n') {
            self.end_directive();
            self.line_has_token = false;
        }
        self.pos = start + len;
        self.push(WHITESPACE, Class::Whitespace, start, 0);
    }

    /// A line comment, which a backslash at the end of a line continues.
    fn line_comment(&mut self) {
        let mut at = self.pos + 2;
        loop {
            let Some(newline) = self.text[at..].iter().position(|&byte| byte == b'\n') else {
                self.pos = self.text.len();
                return;
            };
            let end = at + newline;
            let before = &self.text[self.pos..end];
            if before.ends_with(b"\\") || before.ends_with(b"\\\r") {
                at = end + 1;
                continue;
            }
            self.pos = if before.ends_with(b"\r") { end - 1 } else { end };
            return;
        }
    }

    fn block_comment(&mut self) {
        let start = self.pos;
        if let Some(at) = self.text[start + 2..].windows(2).position(|pair| pair == b"*/") {
            self.pos = start + 2 + at + 2;
        } else {
            self.pos = self.text.len();
            self.error(start, self.pos, "unterminated comment");
        }
    }

    fn token(&mut self) {
        let start = self.pos;
        let header = self.directive.as_ref().is_some_and(|directive| directive.header)
            || self.directive.as_ref().is_some_and(|directive| directive.has_include == 2);
        let kind =
            if header && self.text[start] == b'<' && self.header_name() { HEADER_NAME } else { self.scan() };
        let mut flags = 0;
        if self.directive.is_none() && !self.line_has_token && kind == HASH {
            self.directive = Some(Directive {
                hash: offset(self.pieces.len()),
                name: 0,
                kind: Kind::Unnamed,
                header: false,
                has_include: 0,
            });
            flags = DIRECTIVE | DIRECTIVE_START;
        } else if let Some(directive) = &mut self.directive {
            flags = DIRECTIVE;
            directive.header = false;
            let word = &self.text[start..self.pos];
            directive.has_include = match (directive.has_include, kind) {
                (_, IDENT) if matches!(word, b"__has_include" | b"__has_include_next" | b"__has_embed") => 1,
                (1, L_PAREN) => 2,
                _ => 0,
            };
            if directive.kind == Kind::Unnamed {
                directive.name = offset(self.pieces.len());
                directive.kind = directive_kind(kind, word);
                directive.header = directive.kind == Kind::Include;
            }
        } else {
            self.conditions.token(kind);
        }
        self.line_has_token = true;
        self.push(kind, Class::Token, start, flags);
    }

    /// Reads `<...>` as a header name if the `>` comes before the end of the line.
    fn header_name(&mut self) -> bool {
        let rest = &self.text[self.pos + 1..];
        match rest.iter().position(|&byte| byte == b'>' || byte == b'\n') {
            Some(at) if rest[at] == b'>' => {
                self.pos += at + 2;
                true
            }
            _ => false,
        }
    }

    /// Handles the end of a directive's line, or of the text.
    fn end_directive(&mut self) {
        let Some(directive) = self.directive.take() else { return };
        let Kind::Conditional(which) = directive.kind else { return };
        let first = directive.name as usize + 1;
        let tokens: Vec<(SyntaxKind, &[u8])> = (first..self.pieces.len())
            .filter(|&index| self.pieces[index].class == Class::Token)
            .map(|index| {
                let piece = self.pieces[index];
                let end = self.pieces.get(index + 1).map_or(self.pos, |next| next.start as usize);
                (piece.kind, &self.text[piece.start as usize..end])
            })
            .collect();
        let value = conditions::evaluate(which, &tokens);
        self.conditions.directive(which, value, directive.hash, offset(self.pieces.len()));
    }

    /// Scans one token and returns its kind.
    fn scan(&mut self) -> SyntaxKind {
        let start = self.pos;
        let byte = self.text[start];
        self.pos += 1;
        if let Some(prefix) = raw_prefix(&self.text[start..]) {
            self.pos = start + prefix;
            return self.raw_string(start);
        }
        match byte {
            b'L' | b'U' if matches!(self.byte(0), b'\'' | b'"') => self.quoted(),
            b'u' if matches!(self.byte(0), b'\'' | b'"') => self.quoted(),
            b'u' if self.byte(0) == b'8' && matches!(self.byte(1), b'\'' | b'"') => {
                self.pos += 1;
                self.quoted()
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$' | 0x80.. => {
                self.pos = start + identifier_len(&self.text[start..]);
                keyword(&self.text[start..self.pos]).unwrap_or(IDENT)
            }
            b'0'..=b'9' => self.number(start),
            b'.' if self.byte(0).is_ascii_digit() => self.number(start),
            b'\'' | b'"' => {
                self.pos = start;
                self.quoted()
            }
            _ => self.punctuation(byte),
        }
    }

    /// A preprocessing number from `start`; an integer or floating literal by its form.
    fn number(&mut self, start: usize) -> SyntaxKind {
        self.pos = start;
        let text = self.text;
        loop {
            match text.get(self.pos) {
                Some(b'e' | b'E' | b'p' | b'P') if matches!(text.get(self.pos + 1), Some(b'+' | b'-')) => {
                    self.pos += 2;
                }
                Some(b'\'') if text.get(self.pos + 1).is_some_and(|&byte| is_identifier_byte(byte)) => {
                    self.pos += 2;
                }
                Some(&byte) if is_identifier_byte(byte) || byte == b'.' => self.pos += 1,
                _ => break,
            }
        }
        let number = &text[start..self.pos];
        let hex = number.len() > 1 && number[0] == b'0' && matches!(number[1], b'x' | b'X');
        let float = if hex {
            number.iter().any(|&byte| matches!(byte, b'.' | b'p' | b'P'))
        } else {
            number.iter().any(|&byte| matches!(byte, b'.' | b'e' | b'E'))
        };
        if float { FLOAT_LITERAL } else { INT_LITERAL }
    }

    /// A character or string literal whose quote is at the current position.
    fn quoted(&mut self) -> SyntaxKind {
        let quote = self.text[self.pos];
        let start = self.pos;
        self.pos += 1;
        let kind = if quote == b'"' { STRING_LITERAL } else { CHAR_LITERAL };
        loop {
            match self.text.get(self.pos) {
                Some(&byte) if byte == quote => {
                    self.pos += 1;
                    if kind == CHAR_LITERAL && self.pos == start + 2 {
                        self.literal_error(start, "empty character literal");
                    }
                    self.suffix();
                    return kind;
                }
                Some(b'\\') => self.pos = (self.pos + 2).min(self.text.len()),
                Some(b'\n') | None => {
                    let end = if self.text[..self.pos].ends_with(b"\r") { self.pos - 1 } else { self.pos };
                    self.pos = end;
                    let message = if kind == CHAR_LITERAL {
                        "unterminated character literal"
                    } else {
                        "unterminated string"
                    };
                    self.literal_error(start, message);
                    return kind;
                }
                Some(_) => self.pos += 1,
            }
        }
    }

    /// The suffix of a user-defined literal right after a string or character literal.
    fn suffix(&mut self) {
        if matches!(self.text.get(self.pos), Some(&byte) if byte.is_ascii_alphabetic() || byte == b'_') {
            self.pos += identifier_len(&self.text[self.pos..]);
        }
    }

    /// A raw string literal whose `R"` ends at the current position: the delimiter, at
    /// most 16 characters without spaces, parentheses and backslashes, then `(`, and the
    /// text up to `)`, the delimiter and `"`.
    fn raw_string(&mut self, start: usize) -> SyntaxKind {
        let text = self.text;
        let open = text[self.pos..]
            .iter()
            .take(17)
            .position(|&byte| matches!(byte, b'(' | b' ' | b')' | b'\\' | b'\t' | b'\n' | b'"'));
        let Some(open) = open.filter(|&at| text[self.pos + at] == b'(') else {
            // Not a raw string after all: read it as an ordinary one.
            self.pos -= 1;
            let kind = self.quoted();
            self.literal_error(start, "invalid raw string delimiter");
            return kind;
        };
        let delimiter = &text[self.pos..self.pos + open];
        let mut at = self.pos + open + 1;
        loop {
            let Some(close) = text[at..].iter().position(|&byte| byte == b')') else {
                self.pos = text.len();
                self.literal_error(start, "unterminated raw string");
                return STRING_LITERAL;
            };
            let after = at + close + 1;
            if text[after..].starts_with(delimiter) && text.get(after + delimiter.len()) == Some(&b'"') {
                self.pos = after + delimiter.len() + 1;
                self.suffix();
                return STRING_LITERAL;
            }
            at = after;
        }
    }

    /// Reports an error in a literal, except in the free text of `#error` and `#warning`.
    fn literal_error(&mut self, start: usize, message: &'static str) {
        if !self
            .directive
            .as_ref()
            .is_some_and(|directive| matches!(directive.kind, Kind::Message | Kind::Other))
        {
            self.error(start, self.pos, message);
        }
    }

    fn punctuation(&mut self, byte: u8) -> SyntaxKind {
        let next = self.byte(0);
        let (kind, len) = match byte {
            b'(' => (L_PAREN, 1),
            b')' => (R_PAREN, 1),
            b'{' => (L_BRACE, 1),
            b'}' => (R_BRACE, 1),
            b'[' => (L_BRACK, 1),
            b']' => (R_BRACK, 1),
            b';' => (SEMICOLON, 1),
            b',' => (COMMA, 1),
            b'?' => (QUESTION, 1),
            b'~' => (TILDE, 1),
            b'.' if next == b'.' && self.byte(1) == b'.' => (DOT3, 3),
            b'.' if next == b'*' => (DOT_STAR, 2),
            b'.' => (DOT, 1),
            b'-' => match next {
                b'>' if self.byte(1) == b'*' => (ARROW_STAR, 3),
                b'>' => (ARROW, 2),
                b'-' => (MINUS2, 2),
                b'=' => (MINUS_EQ, 2),
                _ => (MINUS, 1),
            },
            b'+' => match next {
                b'+' => (PLUS2, 2),
                b'=' => (PLUS_EQ, 2),
                _ => (PLUS, 1),
            },
            b'&' => match next {
                b'&' => (AMP2, 2),
                b'=' => (AMP_EQ, 2),
                _ => (AMP, 1),
            },
            b'|' => match next {
                b'|' => (PIPE2, 2),
                b'=' => (PIPE_EQ, 2),
                _ => (PIPE, 1),
            },
            b'*' if next == b'=' => (STAR_EQ, 2),
            b'*' => (STAR, 1),
            b'/' if next == b'=' => (SLASH_EQ, 2),
            b'/' => (SLASH, 1),
            b'^' if next == b'=' => (CARET_EQ, 2),
            b'^' => (CARET, 1),
            b'!' if next == b'=' => (NEQ, 2),
            b'!' => (BANG, 1),
            b'=' if next == b'=' => (EQ2, 2),
            b'=' => (EQ, 1),
            b':' if next == b'>' => (R_BRACK, 2),
            b':' if next == b':' => (COLON2, 2),
            b':' => (COLON, 1),
            b'%' => match next {
                b'=' => (PERCENT_EQ, 2),
                b'>' => (R_BRACE, 2),
                b':' if self.byte(1) == b'%' && self.byte(2) == b':' => (HASH2, 4),
                b':' => (HASH, 2),
                _ => (PERCENT, 1),
            },
            b'<' => match next {
                b'<' if self.byte(1) == b'=' => (LT2_EQ, 3),
                b'<' => (LT2, 2),
                b'=' if self.byte(1) == b'>' => (SPACESHIP, 3),
                b'=' => (LT_EQ, 2),
                // `<::` is `<` and `::`, unless `<:::` or `<::>` follow.
                b':' if self.byte(1) == b':' && !matches!(self.byte(2), b':' | b'>') => (LT, 1),
                b':' => (L_BRACK, 2),
                b'%' => (L_BRACE, 2),
                _ => (LT, 1),
            },
            b'>' if next == b'=' => (GT_EQ, 2),
            b'>' => (GT, 1),
            b'#' if next == b'#' => (HASH2, 2),
            b'#' => (HASH, 1),
            _ => {
                let start = self.pos - 1;
                self.error(start, self.pos, "unexpected character");
                (SyntaxKind::UNKNOWN, 1)
            }
        };
        self.pos += len - 1;
        kind
    }
}

/// The directive named by the token after `#`.
fn directive_kind(kind: SyntaxKind, word: &[u8]) -> Kind {
    match (kind, word) {
        (IF_KW, _) => Kind::Conditional(Conditional::If),
        (ELSE_KW, _) => Kind::Conditional(Conditional::Else),
        (IDENT, b"ifdef") => Kind::Conditional(Conditional::Ifdef),
        (IDENT, b"ifndef") => Kind::Conditional(Conditional::Ifndef),
        (IDENT, b"elif") => Kind::Conditional(Conditional::Elif),
        (IDENT, b"elifdef") => Kind::Conditional(Conditional::Elifdef),
        (IDENT, b"elifndef") => Kind::Conditional(Conditional::Elifndef),
        (IDENT, b"endif") => Kind::Conditional(Conditional::Endif),
        (IDENT, b"include" | b"include_next" | b"import" | b"embed") => Kind::Include,
        (IDENT, b"error" | b"warning") => Kind::Message,
        (
            IDENT,
            b"define" | b"undef" | b"line" | b"pragma" | b"ident" | b"sccs" | b"assert" | b"unassert",
        )
        | (INT_LITERAL, _) => Kind::Named,
        _ => Kind::Other,
    }
}

/// The end of a line continuation at `at`: a backslash, blanks, and a line break.
fn continuation(text: &[u8], at: usize) -> Option<usize> {
    let mut end = at + 1;
    while matches!(text.get(end), Some(b' ' | b'\t')) {
        end += 1;
    }
    match text.get(end) {
        Some(b'\n') => Some(end + 1),
        Some(b'\r') if text.get(end + 1) == Some(&b'\n') => Some(end + 2),
        _ => None,
    }
}

/// The length of the prefix of a raw string literal at the start of `text`, `R"` included.
fn raw_prefix(text: &[u8]) -> Option<usize> {
    let prefix = match text {
        [b'R', b'"', ..] => 2,
        [b'L' | b'u' | b'U', b'R', b'"', ..] => 3,
        [b'u', b'8', b'R', b'"', ..] => 4,
        _ => return None,
    };
    Some(prefix)
}

fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte >= 0x80
}

fn identifier_len(text: &[u8]) -> usize {
    text.iter().position(|&byte| !is_identifier_byte(byte)).unwrap_or(text.len())
}

/// An offset into the text or an index of a piece, both bounded by the text length,
/// which `Lexed` limits to 32 bits.
#[allow(clippy::cast_possible_truncation)]
fn offset(value: usize) -> u32 {
    value as u32
}

/// The second pass: writes the pieces into `Lexed`, collapsing the branches that are not
/// read into `INACTIVE` trivia, and gathers what the parser needs.
fn write(text: &[u8], lexer: Lexer<'_>) -> (Lexed, Tokens) {
    let Lexer { pieces, errors, mut conditions, .. } = lexer;
    let mut out = Lexed::new(text);
    let mut tokens = Tokens::default();
    // Every token is a piece, so this never grows; memory reserved and not written costs
    // nothing.
    let estimate = pieces.len() + 1;
    tokens.flags.reserve(estimate);
    for field in [&mut tokens.view, &mut tokens.starts, &mut tokens.ends, &mut tokens.closers] {
        field.reserve(estimate);
    }
    tokens.kinds.reserve(estimate);
    tokens.line_flags.reserve(estimate);

    // Inactive ranges by start; a range inside an earlier one is covered by it.
    let mut inactive = std::mem::take(&mut conditions.inactive);
    inactive.sort_unstable();
    let end_of = |index: usize| pieces.get(index).map_or(text.len(), |piece| piece.start as usize);
    let mut skipped: Vec<(u32, u32)> = Vec::new();
    let mut ranges = inactive.iter().peekable();
    let mut brackets: Vec<u32> = Vec::new();
    let mut newline = true;
    let mut trivia_since_token = true;
    let mut index = 0;
    while index < pieces.len() {
        while ranges.peek().is_some_and(|range| (range.0 as usize) < index) {
            ranges.next();
        }
        if let Some(&&(start, end)) = ranges.peek()
            && start as usize == index
        {
            let from = pieces[index].start;
            out.trivia(INACTIVE, TriviaClass::Comment, from as usize);
            skipped.push((from, offset(end_of(end as usize))));
            index = end as usize;
            newline = true;
            trivia_since_token = true;
            continue;
        }
        let piece = pieces[index];
        let start = piece.start as usize;
        match piece.class {
            Class::Whitespace | Class::Comment => {
                let class = if piece.class == Class::Comment {
                    TriviaClass::Comment
                } else {
                    TriviaClass::Whitespace
                };
                out.trivia(piece.kind, class, start);
                newline |= text[start..end_of(index + 1)].contains(&b'\n');
                trivia_since_token = true;
            }
            Class::Token => {
                out.token(piece.kind, start);
                let joined = if trivia_since_token { 0 } else { JOINED };
                tokens.flags.push(piece.flags | joined);
                trivia_since_token = false;
                if piece.flags & DIRECTIVE != 0 {
                    newline = true;
                } else {
                    let at = offset(tokens.kinds.len());
                    let mut line = if newline { NEWLINE_BEFORE } else { 0 };
                    if start == 0 || text[start - 1] == b'\n' {
                        line |= LINE_START;
                    }
                    newline = false;
                    tokens.view.push(offset(tokens.flags.len() - 1));
                    tokens.kinds.push(piece.kind);
                    tokens.line_flags.push(line);
                    tokens.starts.push(piece.start);
                    tokens.ends.push(offset(end_of(index + 1)));
                    tokens.closers.push(u32::MAX);
                    tokens.unbalanced |= match_brackets(&mut tokens, &mut brackets, piece.kind, at);
                }
            }
        }
        index += 1;
    }
    out.finish(text.len());
    tokens.unbalanced |= !brackets.is_empty();
    tokens.flags.push(if trivia_since_token { 0 } else { JOINED });
    tokens.view.push(offset(tokens.flags.len() - 1));
    tokens.kinds.push(SyntaxKind::EOF);
    tokens.line_flags.push(if newline { NEWLINE_BEFORE } else { 0 });
    tokens.starts.push(offset(text.len()));
    tokens.ends.push(offset(text.len()));
    tokens.closers.push(u32::MAX);

    let inside = |at: u32| {
        let after = skipped.partition_point(|range| range.0 <= at);
        after > 0 && at < skipped[after - 1].1
    };
    let mut all: Vec<(u32, u32, &'static str)> =
        errors.into_iter().filter(|error| !inside(error.0)).collect();
    for (piece, message) in conditions.errors {
        let start = pieces[piece as usize].start;
        if !inside(start) {
            all.push((start, offset(end_of(piece as usize + 1)), message));
        }
    }
    all.sort_unstable();
    for (start, end, message) in all {
        out.error(start as usize, end as usize, message);
    }
    (out, tokens)
}

/// Records the closer of a bracket. Returns whether the brackets are found unbalanced.
fn match_brackets(tokens: &mut Tokens, open: &mut Vec<u32>, kind: SyntaxKind, at: u32) -> bool {
    let opener = match kind {
        L_PAREN | L_BRACK | L_BRACE => {
            open.push(at);
            return false;
        }
        R_PAREN => L_PAREN,
        R_BRACK => L_BRACK,
        R_BRACE => L_BRACE,
        _ => return false,
    };
    let kinds = &tokens.kinds;
    let matches = |index: &u32| kinds[*index as usize] == opener;
    // One unclosed bracket of another kind is skipped, as in `f(a[0)`.
    let depth = open.len();
    let found = match open.last() {
        Some(top) if matches(top) => Some(depth - 1),
        Some(_) if depth >= 2 && matches(&open[depth - 2]) => Some(depth - 2),
        _ => None,
    };
    let Some(found) = found else { return true };
    let index = open[found];
    open.truncate(found);
    tokens.closers[index as usize] = at;
    found != depth - 1
}
