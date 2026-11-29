//! The lexer, after the lexical structure PHP's own scanner implements.
//!
//! A file starts as inline HTML and switches to PHP code at `<?php` or `<?=`, and back at
//! `?>`. Inside code, strings with interpolation switch to string text, which can switch
//! back to code inside `{$...}` and `${...}`. The lexer keeps these modes on a stack and
//! walks the text once; every byte ends up in a token or a trivia piece. Short open tags
//! (`<?` alone) are off, as in PHP's recommended configuration, so `<?xml` is HTML.
//!
//! Beside the tokens, the lexer records whether the brackets of the file are balanced,
//! which the parser uses for recovery.

use tx0_syntax::scan::{ByteSet, blank_run, find_any3, find_byte};
use tx0_syntax::{Lexed, SyntaxKind, TriviaClass};

/// Open brackets a closer that does not match the innermost one is looked for among.
const BRACKET_LOOKBACK: usize = 64;

use crate::kind::*;

/// What the parser needs to know about the tokens beyond what the tree holds.
#[derive(Debug, Default)]
pub(crate) struct Tokens {
    /// Whether some bracket is closed by a bracket of another kind or not at all. Valid
    /// programs are always balanced.
    pub(crate) unbalanced: bool,
}

/// Lexes `text`.
pub(crate) fn lex(text: &[u8]) -> (Lexed, Tokens) {
    let mut lexer = Lexer {
        src: text,
        pos: 0,
        out: Lexed::new(text),
        frames: vec![Frame::Html],
        brackets: Vec::new(),
        unbalanced: false,
        last: SyntaxKind::EOF,
        comment_after_last: false,
        halt: None,
    };
    lexer.run();
    (lexer.out, Tokens { unbalanced: lexer.unbalanced })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    /// Text outside the PHP tags.
    Html,
    /// PHP code. Inside an interpolation, `braces` counts the open `{` so that the
    /// matching `}` ends it.
    Php { interpolation: bool, braces: u32 },
    /// The text of a string with interpolation.
    Text(Quote),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quote {
    Double,
    Backtick,
    /// A heredoc, or a nowdoc without interpolation, whose label is `label` in the text.
    Heredoc {
        label_start: usize,
        label_end: usize,
        nowdoc: bool,
    },
}

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    out: Lexed,
    frames: Vec<Frame>,
    /// The open brackets, by the kind that closes them.
    brackets: Vec<SyntaxKind>,
    unbalanced: bool,
    /// The last significant token.
    last: SyntaxKind,
    /// Whether a comment came between the last significant token and the current one.
    comment_after_last: bool,
    /// After `__halt_compiler`: how many more tokens are code before the rest of the file
    /// is data.
    halt: Option<u8>,
}

fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80
}

fn is_ident_part(byte: u8) -> bool {
    IDENT_PART.contains(byte)
}

/// The bytes of names after the first: ASCII letters, digits, `_` and every byte from 0x80.
const IDENT_PART: ByteSet = ByteSet::new(b"_", &[(b'a', b'z'), (b'A', b'Z'), (b'0', b'9'), (0x80, 0xff)]);

impl Lexer<'_> {
    fn run(&mut self) {
        while self.pos < self.src.len() {
            match *self.frames.last().unwrap_or(&Frame::Html) {
                Frame::Html => self.html(),
                Frame::Php { .. } => {
                    self.trivia();
                    if self.pos < self.src.len() {
                        self.code_token();
                    }
                }
                Frame::Text(quote) => self.text(quote),
            }
        }
        if self.frames.iter().any(|frame| matches!(frame, Frame::Text(_))) {
            let end = self.src.len();
            self.out.error(end, end, "unterminated string");
        }
        self.unbalanced |= !self.brackets.is_empty();
        self.out.finish(self.src.len());
    }

    fn byte(&self, at: usize) -> u8 {
        self.src.get(at).copied().unwrap_or(0)
    }

    fn push(&mut self, kind: SyntaxKind, start: usize) {
        self.out.token(kind, start);
        self.last = kind;
        self.track_brackets(kind);
    }

    fn track_brackets(&mut self, kind: SyntaxKind) {
        match kind {
            L_PAREN => self.brackets.push(R_PAREN),
            L_BRACK | ATTR_OPEN => self.brackets.push(R_BRACK),
            L_BRACE | CURLY_OPEN | DOLLAR_BRACE => self.brackets.push(R_BRACE),
            R_PAREN | R_BRACK | R_BRACE => {
                if self.brackets.last() == Some(&kind) {
                    self.brackets.pop();
                } else {
                    self.unbalanced = true;
                    // Only the innermost few are looked at, so that a long run of closers
                    // that match nothing costs no scan of the whole stack each.
                    let len = self.brackets.len();
                    let near =
                        self.brackets.iter().rev().take(BRACKET_LOOKBACK).position(|&closer| closer == kind);
                    if let Some(back) = near {
                        self.brackets.truncate(len - 1 - back);
                    }
                }
            }
            _ => {}
        }
    }

    /// Inline HTML up to the next opening tag, and the tag.
    fn html(&mut self) {
        let start = self.pos;
        let mut at = start;
        let found = loop {
            let Some(offset) = self.src[at..].iter().position(|&b| b == b'<') else { break None };
            at += offset;
            if self.byte(at + 1) == b'?' {
                if self.byte(at + 2) == b'=' {
                    break Some((at, 3, OPEN_TAG_ECHO));
                }
                let word = self.src.get(at + 2..at + 5);
                if word.is_some_and(|w| w.eq_ignore_ascii_case(b"php"))
                    && matches!(self.src.get(at + 5), None | Some(b' ' | b'\t' | b'\n' | b'\r'))
                {
                    break Some((at, 5, OPEN_TAG));
                }
            }
            at += 1;
        };
        let Some((tag, len, kind)) = found else {
            self.push(INLINE_HTML, start);
            self.pos = self.src.len();
            return;
        };
        if tag > start {
            self.push(INLINE_HTML, start);
        }
        self.push(kind, tag);
        self.pos = tag + len;
        self.frames.clear();
        self.frames.push(Frame::Php { interpolation: false, braces: 0 });
    }

    /// Whitespace and comments before a token of code.
    fn trivia(&mut self) {
        self.comment_after_last = false;
        loop {
            let start = self.pos;
            match self.byte(start) {
                b' ' | b'\t' | b'\n' | b'\r' if start < self.src.len() => {
                    // Runs of spaces and tabs, the indentation, are skipped a word at a time.
                    let mut end = blank_run(self.src, start);
                    while matches!(self.byte(end), b'\n' | b'\r') {
                        end = blank_run(self.src, end + 1);
                    }
                    self.pos = end;
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                }
                b'#' if self.byte(start + 1) != b'[' => self.line_comment(start),
                b'/' if self.byte(start + 1) == b'/' => self.line_comment(start),
                b'/' if self.byte(start + 1) == b'*' => {
                    let doc = self.byte(start + 2) == b'*'
                        && matches!(self.byte(start + 3), b' ' | b'\t' | b'\n' | b'\r');
                    let body = start + 2;
                    // The first `*` followed by `/`, found a word at a time.
                    let mut from = body;
                    let end = loop {
                        match find_byte(b'*', self.src, from) {
                            Some(star) if self.byte(star + 1) == b'/' => break Some(star),
                            Some(star) => from = star + 1,
                            None => break None,
                        }
                    };
                    if let Some(star) = end {
                        self.pos = star + 2;
                    } else {
                        self.pos = self.src.len();
                        self.out.error(start, self.pos, "unterminated comment");
                    }
                    let kind = if doc { DOC_COMMENT } else { BLOCK_COMMENT };
                    self.out.trivia(kind, TriviaClass::Comment, start);
                    self.comment_after_last = true;
                }
                _ => return,
            }
        }
    }

    /// A comment from `//` or `#` to the end of the line or to a closing tag, which ends
    /// it as it ends the code.
    fn line_comment(&mut self, start: usize) {
        // A line break, or `?` followed by `>`, found a word at a time.
        let mut from = start + 1;
        self.pos = loop {
            match find_any3(*b"\n\r?", self.src, from) {
                Some(found) if self.src[found] != b'?' || self.byte(found + 1) == b'>' => break found,
                Some(found) => from = found + 1,
                None => break self.src.len(),
            }
        };
        self.out.trivia(LINE_COMMENT, TriviaClass::Comment, start);
        self.comment_after_last = true;
    }

    /// One token of code.
    fn code_token(&mut self) {
        if self.halt == Some(0) {
            self.halt = None;
            self.push(INLINE_HTML, self.pos);
            self.pos = self.src.len();
            return;
        }
        let start = self.pos;
        let kind = self.scan_code(start);
        if kind != SyntaxKind::EOF {
            self.push(kind, start);
        }
        if let Some(left) = self.halt {
            self.halt = Some(left.saturating_sub(1));
            if matches!(kind, SEMICOLON | CLOSE_TAG) {
                self.halt = Some(0);
            }
            if self.halt == Some(0) && self.pos < self.src.len() {
                self.halt = None;
                self.push(INLINE_HTML, self.pos);
                self.pos = self.src.len();
            }
        }
        if kind == HALT_COMPILER_KW {
            self.halt = Some(3);
        }
    }

    /// Scans the token at `start`, moves past it and returns its kind, or EOF when the
    /// token was pushed already.
    #[allow(clippy::too_many_lines)]
    fn scan_code(&mut self, start: usize) -> SyntaxKind {
        let b = self.src[start];
        let next = self.byte(start + 1);
        let third = self.byte(start + 2);
        let (kind, len) = match b {
            b'$' if is_ident_start(next) => {
                self.pos = self.ident_end(start + 1);
                return VAR_NAME;
            }
            b'$' => (DOLLAR, 1),
            b'\\' if is_ident_start(next) => return self.name(start),
            b'\\' => (BACKSLASH, 1),
            _ if is_ident_start(b) => return self.name(start),
            b'0'..=b'9' => return self.number(start),
            b'.' if next.is_ascii_digit() => return self.number(start),
            b'\'' => return self.single_quoted(start),
            b'"' => return self.double_quoted(start),
            b'`' => {
                self.push(BACKTICK, start);
                self.pos = start + 1;
                self.frames.push(Frame::Text(Quote::Backtick));
                return SyntaxKind::EOF;
            }
            b'<' if next == b'<' && third == b'<' && self.heredoc(start) => return SyntaxKind::EOF,
            b'(' => match self.cast(start) {
                Some(end) => {
                    self.pos = end;
                    return CAST;
                }
                None => (L_PAREN, 1),
            },
            b'{' => {
                if let Some(Frame::Php { interpolation: true, braces }) = self.frames.last_mut() {
                    *braces += 1;
                }
                (L_BRACE, 1)
            }
            b'}' => {
                if let Some(Frame::Php { interpolation: true, braces }) = self.frames.last_mut() {
                    if *braces == 0 {
                        self.frames.pop();
                    } else {
                        *braces -= 1;
                    }
                }
                (R_BRACE, 1)
            }
            b'?' if next == b'>' => {
                let mut end = start + 2;
                if self.byte(end) == b'\r' {
                    end += 1;
                }
                if self.byte(end) == b'\n' {
                    end += 1;
                }
                self.pos = end;
                self.frames.clear();
                self.frames.push(Frame::Html);
                return CLOSE_TAG;
            }
            b'?' if next == b'-' && third == b'>' => (NULLSAFE_ARROW, 3),
            b'?' if next == b'?' && third == b'=' => (QUESTION2_EQ, 3),
            b'?' if next == b'?' => (QUESTION2, 2),
            b'?' => (QUESTION, 1),
            b'#' => (ATTR_OPEN, 2),
            b';' => (SEMICOLON, 1),
            b',' => (COMMA, 1),
            b')' => (R_PAREN, 1),
            b'[' => (L_BRACK, 1),
            b']' => (R_BRACK, 1),
            b'.' if next == b'.' && third == b'.' => (DOT3, 3),
            b'.' if next == b'=' => (DOT_EQ, 2),
            b'.' => (DOT, 1),
            b'-' if next == b'>' => (ARROW, 2),
            b'-' if next == b'-' => (MINUS2, 2),
            b'-' if next == b'=' => (MINUS_EQ, 2),
            b'-' => (MINUS, 1),
            b'+' if next == b'+' => (PLUS2, 2),
            b'+' if next == b'=' => (PLUS_EQ, 2),
            b'+' => (PLUS, 1),
            b':' if next == b':' => (COLON2, 2),
            b':' => (COLON, 1),
            b'=' if next == b'=' && third == b'=' => (EQ3, 3),
            b'=' if next == b'=' => (EQ2, 2),
            b'=' if next == b'>' => (FAT_ARROW, 2),
            b'=' => (EQ, 1),
            b'!' if next == b'=' && third == b'=' => (NEQ2, 3),
            b'!' if next == b'=' => (NEQ, 2),
            b'!' => (BANG, 1),
            b'<' if next == b'=' && third == b'>' => (SPACESHIP, 3),
            b'<' if next == b'<' && third == b'=' => (LT2_EQ, 3),
            b'<' if next == b'<' => (LT2, 2),
            b'<' if next == b'=' => (LT_EQ, 2),
            b'<' if next == b'>' => (NEQ, 2),
            b'<' => (LT, 1),
            b'>' if next == b'>' && third == b'=' => (GT2_EQ, 3),
            b'>' if next == b'>' => (GT2, 2),
            b'>' if next == b'=' => (GT_EQ, 2),
            b'>' => (GT, 1),
            b'*' if next == b'*' && third == b'=' => (STAR2_EQ, 3),
            b'*' if next == b'*' => (STAR2, 2),
            b'*' if next == b'=' => (STAR_EQ, 2),
            b'*' => (STAR, 1),
            b'/' if next == b'=' => (SLASH_EQ, 2),
            b'/' => (SLASH, 1),
            b'%' if next == b'=' => (PERCENT_EQ, 2),
            b'%' => (PERCENT, 1),
            b'&' if next == b'&' => (AMP2, 2),
            b'&' if next == b'=' => (AMP_EQ, 2),
            b'&' => (AMP, 1),
            b'|' if next == b'|' => (PIPE2, 2),
            b'|' if next == b'>' => (PIPE_GT, 2),
            b'|' if next == b'=' => (PIPE_EQ, 2),
            b'|' => (PIPE, 1),
            b'^' if next == b'=' => (CARET_EQ, 2),
            b'^' => (CARET, 1),
            b'~' => (TILDE, 1),
            b'@' => (AT, 1),
            _ => {
                self.out.error(start, start + 1, "unexpected character");
                (SyntaxKind::UNKNOWN, 1)
            }
        };
        self.pos = start + len;
        kind
    }

    fn ident_end(&self, at: usize) -> usize {
        IDENT_PART.run(self.src, at)
    }

    /// A name, which may be qualified with backslashes, or a keyword.
    fn name(&mut self, start: usize) -> SyntaxKind {
        let mut at = if self.src[start] == b'\\' { start + 1 } else { start };
        at = self.ident_end(at);
        let mut qualified = self.src[start] == b'\\';
        while self.byte(at) == b'\\' && is_ident_start(self.byte(at + 1)) {
            qualified = true;
            at = self.ident_end(at + 1);
        }
        self.pos = at;
        if qualified {
            return QUALIFIED_NAME;
        }
        // A keyword is a member name right after `->` or `?->`, with only whitespace
        // between, as in PHP, whose lexer keeps looking for a property name across
        // whitespace only. After a comment it is the keyword again.
        if matches!(self.last, ARROW | NULLSAFE_ARROW) && !self.comment_after_last {
            return IDENT;
        }
        keyword(&self.src[start..at]).unwrap_or(IDENT)
    }

    /// An integer or floating-point literal, with `_` between digits.
    fn number(&mut self, start: usize) -> SyntaxKind {
        let digits = |lexer: &Self, mut at: usize, valid: fn(u8) -> bool| {
            while at < lexer.src.len() && (valid(lexer.src[at]) || lexer.src[at] == b'_') {
                at += 1;
            }
            at
        };
        if self.src[start] == b'0' {
            let radix: Option<fn(u8) -> bool> = match self.byte(start + 1) {
                b'x' | b'X' => Some(|b: u8| b.is_ascii_hexdigit()),
                b'b' | b'B' => Some(|b: u8| b == b'0' || b == b'1'),
                b'o' | b'O' => Some(|b: u8| (b'0'..=b'7').contains(&b)),
                _ => None,
            };
            if let Some(valid) = radix
                && valid(self.byte(start + 2))
            {
                self.pos = digits(self, start + 2, valid);
                return INT;
            }
        }
        let mut at = digits(self, start, |b| b.is_ascii_digit());
        let mut kind = INT;
        if self.byte(at) == b'.' && !(self.byte(at + 1) == b'.' && self.byte(at + 2) == b'.') {
            kind = FLOAT;
            at = digits(self, at + 1, |b| b.is_ascii_digit());
        }
        if matches!(self.byte(at), b'e' | b'E') {
            let sign = usize::from(matches!(self.byte(at + 1), b'+' | b'-'));
            if self.byte(at + 1 + sign).is_ascii_digit() {
                kind = FLOAT;
                at = digits(self, at + 1 + sign, |b| b.is_ascii_digit());
            }
        }
        self.pos = at;
        kind
    }

    fn single_quoted(&mut self, start: usize) -> SyntaxKind {
        let mut at = start + 1;
        while at < self.src.len() {
            match self.src[at] {
                b'\\' => at += 2,
                b'\'' => {
                    self.pos = at + 1;
                    return STRING;
                }
                _ => at += 1,
            }
        }
        self.pos = self.src.len();
        self.out.error(start, self.pos, "unterminated string");
        STRING
    }

    /// A double-quoted string: one token if nothing in it is interpolated, otherwise its
    /// opening quote, after which the string's text is lexed in its own mode.
    fn double_quoted(&mut self, start: usize) -> SyntaxKind {
        let mut at = start + 1;
        while at < self.src.len() {
            match self.src[at] {
                b'\\' => at += 2,
                b'"' => {
                    self.pos = at + 1;
                    return STRING;
                }
                b'$' if is_ident_start(self.byte(at + 1)) || self.byte(at + 1) == b'{' => break,
                b'{' if self.byte(at + 1) == b'$' => break,
                _ => at += 1,
            }
        }
        if at >= self.src.len() {
            self.pos = self.src.len();
            self.out.error(start, self.pos, "unterminated string");
            return STRING;
        }
        self.pos = start + 1;
        self.frames.push(Frame::Text(Quote::Double));
        DQUOTE
    }

    /// `<<<LABEL`, `<<<"LABEL"` or `<<<'LABEL'` and the line break after it. Returns
    /// false, consuming nothing, if the text does not have that shape.
    fn heredoc(&mut self, start: usize) -> bool {
        let mut at = start + 3;
        while matches!(self.byte(at), b' ' | b'\t') {
            at += 1;
        }
        let quote = self.byte(at);
        let quoted = quote == b'\'' || quote == b'"';
        if quoted {
            at += 1;
        }
        if !is_ident_start(self.byte(at)) {
            return false;
        }
        let label_start = at;
        let label_end = self.ident_end(at);
        at = label_end;
        if quoted {
            if self.byte(at) != quote {
                return false;
            }
            at += 1;
        }
        match self.byte(at) {
            b'\n' => at += 1,
            b'\r' => at += if self.byte(at + 1) == b'\n' { 2 } else { 1 },
            _ => return false,
        }
        self.push(HEREDOC_START, start);
        self.pos = at;
        let nowdoc = quote == b'\'';
        self.frames.push(Frame::Text(Quote::Heredoc { label_start, label_end, nowdoc }));
        true
    }

    /// A cast such as `(int)` or `( string )`, ending after the `)`.
    fn cast(&self, start: usize) -> Option<usize> {
        const CASTS: [&[u8]; 13] = [
            b"int", b"integer", b"bool", b"boolean", b"float", b"double", b"real", b"string", b"binary",
            b"array", b"object", b"unset", b"void",
        ];
        let blank = |b: u8| b == b' ' || b == b'\t';
        let mut at = start + 1;
        while blank(self.byte(at)) {
            at += 1;
        }
        let word_start = at;
        while self.byte(at).is_ascii_alphabetic() {
            at += 1;
        }
        let word = &self.src[word_start..at];
        while blank(self.byte(at)) {
            at += 1;
        }
        if self.byte(at) != b')' {
            return None;
        }
        CASTS.iter().any(|cast| cast.eq_ignore_ascii_case(word)).then_some(at + 1)
    }

    /// The text of a string with interpolation, up to the next interpolation or the end.
    fn text(&mut self, quote: Quote) {
        let start = self.pos;
        let mut at = start;
        let (heredoc, nowdoc) = match quote {
            Quote::Heredoc { nowdoc, .. } => (true, nowdoc),
            _ => (false, false),
        };
        loop {
            if heredoc
                && self.at_line_start(at)
                && let Some(end) = self.closing_label(at, quote)
            {
                self.fragment(start, at);
                self.push(HEREDOC_END, at);
                self.pos = end;
                self.frames.pop();
                return;
            }
            if at >= self.src.len() {
                self.fragment(start, at);
                self.pos = self.src.len();
                self.frames.pop();
                return;
            }
            let b = self.src[at];
            let next = self.byte(at + 1);
            match b {
                b'\\' if !nowdoc => at = (at + 2).min(self.src.len()),
                b'"' if quote == Quote::Double => {
                    self.fragment(start, at);
                    self.push(DQUOTE, at);
                    self.pos = at + 1;
                    self.frames.pop();
                    return;
                }
                b'`' if quote == Quote::Backtick => {
                    self.fragment(start, at);
                    self.push(BACKTICK, at);
                    self.pos = at + 1;
                    self.frames.pop();
                    return;
                }
                b'$' if !nowdoc && is_ident_start(next) => {
                    self.fragment(start, at);
                    self.simple_interpolation(at);
                    return;
                }
                b'$' if !nowdoc && next == b'{' => {
                    self.fragment(start, at);
                    self.push(DOLLAR_BRACE, at);
                    self.pos = at + 2;
                    self.frames.push(Frame::Php { interpolation: true, braces: 0 });
                    return;
                }
                b'{' if !nowdoc && next == b'$' => {
                    self.fragment(start, at);
                    self.push(CURLY_OPEN, at);
                    self.pos = at + 1;
                    self.frames.push(Frame::Php { interpolation: true, braces: 0 });
                    return;
                }
                _ => at += 1,
            }
        }
    }

    fn fragment(&mut self, start: usize, end: usize) {
        if end > start {
            self.push(STRING_FRAGMENT, start);
        }
    }

    fn at_line_start(&self, at: usize) -> bool {
        match at.checked_sub(1).map(|before| self.src[before]) {
            Some(b'\n') => true,
            Some(b'\r') => self.byte(at) != b'\n',
            _ => false,
        }
    }

    /// The end of the heredoc's closing label if it starts the line at `at`, after blanks.
    fn closing_label(&self, at: usize, quote: Quote) -> Option<usize> {
        let Quote::Heredoc { label_start, label_end, .. } = quote else { return None };
        let mut at = at;
        while matches!(self.byte(at), b' ' | b'\t') {
            at += 1;
        }
        let label = &self.src[label_start..label_end];
        let end = at + label.len();
        (self.src.get(at..end) == Some(label) && !is_ident_part(self.byte(end))).then_some(end)
    }

    /// `$name`, `$name[key]` and `$name->property` inside a string.
    fn simple_interpolation(&mut self, start: usize) {
        let end = self.ident_end(start + 1);
        self.push(VAR_NAME, start);
        self.pos = end;
        let next = self.byte(end);
        if next == b'[' {
            let key = end + 1;
            let negative = self.byte(key) == b'-' && self.byte(key + 1).is_ascii_digit();
            let key_start = key + usize::from(negative);
            let (kind, key_end) = match self.byte(key_start) {
                b if b.is_ascii_digit() => (
                    INT,
                    self.src[key_start..]
                        .iter()
                        .position(|b| !b.is_ascii_digit())
                        .map_or(self.src.len(), |n| key_start + n),
                ),
                b if is_ident_start(b) && !negative => (IDENT, self.ident_end(key_start)),
                b'$' if !negative && is_ident_start(self.byte(key_start + 1)) => {
                    (VAR_NAME, self.ident_end(key_start + 1))
                }
                _ => return,
            };
            if self.byte(key_end) != b']' {
                return;
            }
            self.push(L_BRACK, end);
            if negative {
                self.push(MINUS, key);
            }
            self.push(kind, key_start);
            self.push(R_BRACK, key_end);
            self.pos = key_end + 1;
        } else if next == b'-' && self.byte(end + 1) == b'>' && is_ident_start(self.byte(end + 2)) {
            self.push(ARROW, end);
            self.push(IDENT, end + 2);
            self.pos = self.ident_end(end + 2);
        } else if next == b'?'
            && self.byte(end + 1) == b'-'
            && self.byte(end + 2) == b'>'
            && is_ident_start(self.byte(end + 3))
        {
            self.push(NULLSAFE_ARROW, end);
            self.push(IDENT, end + 3);
            self.pos = self.ident_end(end + 3);
        }
    }
}
