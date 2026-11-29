//! The lexer, after "Lexical structure" in the Kotlin specification.
//!
//! One pass over the text, with a stack of modes for strings and the templates inside them:
//! a `"` or `"""` with templates enters a string, `${` in a string enters code, and the `}`
//! that closes it returns to the string. Every byte ends up in a token or a trivia piece.
//! Malformed literals keep their extent and get an error, and bytes that start no token
//! become `UNKNOWN` tokens.
//!
//! Beside the tokens, the lexer records what the parser needs to decide between readings
//! without looking far ahead: which tokens follow the previous one without trivia, which
//! follow a line break, where each bracket is closed, and where each `<` that may open type
//! arguments is closed.

use tx0_syntax::scan::{ByteSet, blank_run, find_any3};
use tx0_syntax::{Lexed, SyntaxKind, TokenSet, TriviaClass};

use crate::kind::*;

/// The token follows the previous one without trivia between them.
pub(crate) const JOINED: u8 = 1;
/// A line break comes between the previous token and this one.
pub(crate) const NEWLINE: u8 = 2;

/// What the parser needs to know about the tokens beyond what the tree holds. Indices are
/// token indices, EOF included.
#[derive(Debug, Default)]
pub(crate) struct Tokens {
    pub(crate) kinds: Vec<SyntaxKind>,
    pub(crate) flags: Vec<u8>,
    /// For a `(`, `[`, `{` or `${`, the index of the token that closes it. For a `<`, the
    /// index of the `>` that closes it if everything between them can be part of type
    /// arguments, as in `Map<K, List<V>>`. `u32::MAX` for other tokens and where there is
    /// no closer.
    pub(crate) closers: Vec<u32>,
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
        tokens: Tokens::default(),
        brackets: Vec::new(),
        angles: Vec::new(),
        modes: Vec::new(),
        trivia_mark: 0,
        newline: false,
    };
    let estimate = text.len() / 4 + 16;
    lexer.tokens.kinds.reserve(estimate);
    lexer.tokens.flags.reserve(estimate);
    lexer.tokens.closers.reserve(estimate);
    lexer.run();
    (lexer.out, lexer.tokens)
}

/// Where the lexer is: in a string, or in the code of a template inside a string. Outside
/// any string the stack is empty.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// In a string, raw (`"""`) or not, whose templates start with this many `$`: more
    /// than one after a prefix such as `$$"`.
    String { raw: bool, dollars: usize },
    /// In the expression of `${...}`.
    Template,
}

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    out: Lexed,
    tokens: Tokens,
    /// Indices of the open `(`, `[`, `{` and `${`.
    brackets: Vec<u32>,
    /// The `<` that may open type arguments and are not closed yet: their index and the
    /// number of open brackets when they were seen.
    angles: Vec<(u32, usize)>,
    modes: Vec<Mode>,
    /// Number of trivia pieces when the last token was pushed.
    trivia_mark: usize,
    /// Whether the trivia since the last token holds a line break.
    newline: bool,
}

impl Lexer<'_> {
    fn run(&mut self) {
        self.start_of_file();
        loop {
            if let Some(&Mode::String { raw, dollars }) = self.modes.last() {
                if self.pos >= self.src.len() {
                    break;
                }
                self.string_body(raw, dollars);
                continue;
            }
            self.trivia();
            if self.pos >= self.src.len() {
                break;
            }
            let start = self.pos;
            let kind = self.token();
            self.push(kind, start);
        }
        if let Some(Mode::String { .. }) = self.modes.last() {
            self.error(self.src.len(), self.src.len(), "unclosed string");
        }
        self.tokens.unbalanced |= !self.brackets.is_empty();
        let joined = !self.tokens.kinds.is_empty() && self.out.trivia_pieces().len() == self.trivia_mark;
        self.out.finish(self.src.len());
        self.tokens.kinds.push(SyntaxKind::EOF);
        self.tokens.flags.push(if joined { JOINED } else { 0 } | if self.newline { NEWLINE } else { 0 });
        self.tokens.closers.push(u32::MAX);
    }

    /// A byte order mark, and a shebang line as scripts start with, are trivia of the first
    /// token.
    fn start_of_file(&mut self) {
        if self.src.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        if self.src[self.pos..].starts_with(b"#!") {
            let start = self.pos;
            self.pos = line_end(self.src, start);
            self.out.trivia(SHEBANG, TriviaClass::Comment, start);
        }
    }

    fn push(&mut self, kind: SyntaxKind, start: usize) {
        let mut flags = 0;
        if !self.tokens.kinds.is_empty() && self.out.trivia_pieces().len() == self.trivia_mark {
            flags |= JOINED;
        }
        if self.newline {
            flags |= NEWLINE;
            self.newline = false;
        }
        self.out.token(kind, start);
        self.trivia_mark = self.out.trivia_pieces().len();
        let index = self.next_index();
        self.tokens.kinds.push(kind);
        self.tokens.flags.push(flags);
        self.tokens.closers.push(u32::MAX);
        self.match_brackets(kind, index);
        self.match_angles(kind, index);
    }

    /// Index of the token about to be pushed.
    #[allow(clippy::cast_possible_truncation)]
    fn next_index(&self) -> u32 {
        // Lexed limits the text, and with it the number of tokens, to 32 bits.
        self.tokens.kinds.len() as u32
    }

    fn match_brackets(&mut self, kind: SyntaxKind, index: u32) {
        let open = match kind {
            L_PAREN | L_BRACK | L_BRACE | TEMPLATE_START => {
                self.brackets.push(index);
                return;
            }
            R_PAREN => L_PAREN,
            R_BRACK => L_BRACK,
            R_BRACE => L_BRACE,
            TEMPLATE_END => TEMPLATE_START,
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

    /// Matches `<` and `>` across the tokens that can appear in type arguments, function
    /// types among them. Any other token, and a bracket closed that was opened before the
    /// `<`, ends the chance that an open `<` starts type arguments.
    fn match_angles(&mut self, kind: SyntaxKind, index: u32) {
        const INSIDE: TokenSet = NAME_TOKENS
            .union(TokenSet::new(&[COMMA, DOT, QUESTION, STAR, ARROW, COLON, AT, IN_KW, AMP, L_PAREN]));
        if kind == LT {
            self.angles.push((index, self.brackets.len()));
            return;
        }
        let Some(&(open, depth)) = self.angles.last() else { return };
        match kind {
            GT if self.brackets.len() == depth => {
                self.angles.pop();
                self.tokens.closers[open as usize] = index;
            }
            R_PAREN if self.brackets.len() >= depth => {}
            _ if INSIDE.contains(kind) => {}
            _ => self.angles.clear(),
        }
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
                b' ' | b'\t' | b'\n' | b'\r' | 0x0c => {
                    // Runs of spaces and tabs, the indentation, are skipped a word at a time.
                    let mut end = blank_run(self.src, start);
                    while let Some(&byte @ (b'\n' | b'\r' | 0x0c)) = self.src.get(end) {
                        self.newline |= byte != 0x0c;
                        end = blank_run(self.src, end + 1);
                    }
                    self.pos = end;
                    self.out.trivia(WHITESPACE, TriviaClass::Whitespace, start);
                }
                b'/' if self.peek(1) == b'/' => {
                    self.pos = line_end(self.src, start);
                    self.out.trivia(LINE_COMMENT, TriviaClass::Comment, start);
                }
                b'/' if self.peek(1) == b'*' => {
                    let kind = if self.peek(2) == b'*' && self.peek(3) != b'/' {
                        DOC_COMMENT
                    } else {
                        BLOCK_COMMENT
                    };
                    self.block_comment(start);
                    self.out.trivia(kind, TriviaClass::Comment, start);
                }
                _ => break,
            }
        }
    }

    /// A block comment, which may nest, from its `/*` at `start`.
    fn block_comment(&mut self, start: usize) {
        let mut depth = 0usize;
        let mut at = start;
        while at < self.src.len() {
            match (self.src[at], self.src.get(at + 1).copied().unwrap_or(0)) {
                (b'/', b'*') => {
                    depth += 1;
                    at += 2;
                }
                (b'*', b'/') => {
                    depth -= 1;
                    at += 2;
                    if depth == 0 {
                        self.pos = at;
                        return;
                    }
                }
                (b'\n' | b'\r', _) => {
                    self.newline = true;
                    at += 1;
                }
                _ => at += 1,
            }
        }
        self.pos = self.src.len();
        self.error(start, self.pos, "unclosed comment");
    }

    /// Lexes one significant token outside strings, and returns its kind.
    fn token(&mut self) -> SyntaxKind {
        let start = self.pos;
        let byte = self.src[start];
        self.pos += 1;
        let next = self.peek(0);
        let (kind, len) = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => return self.identifier(start),
            b'`' => return self.quoted_identifier(start),
            0x80.. => return self.non_ascii(start),
            b'0'..=b'9' => return self.number(start),
            b'.' if next.is_ascii_digit() => return self.number(start),
            b'"' => return self.string_start(start, start, 1),
            b'$' => {
                let run = 1 + self.src[self.pos..].iter().take_while(|&&b| b == b'$').count();
                if self.src.get(start + run) == Some(&b'"') {
                    return self.string_start(start, start + run, run);
                }
                self.error(start, start + 1, "illegal character");
                (SyntaxKind::UNKNOWN, 1)
            }
            b'\'' => return self.char_literal(start),
            b'(' => (L_PAREN, 1),
            b')' => (R_PAREN, 1),
            b'{' => (L_BRACE, 1),
            b'}' => {
                let kind = self.closing_brace();
                if kind == TEMPLATE_END {
                    self.modes.pop();
                }
                (kind, 1)
            }
            b'[' => (L_BRACK, 1),
            b']' => (R_BRACK, 1),
            b';' => (SEMICOLON, 1),
            b',' => (COMMA, 1),
            b'@' => (AT, 1),
            b'?' if next == b'.' => (SAFE_DOT, 2),
            b'?' if next == b':' && self.peek(1) != b':' => (ELVIS, 2),
            b'?' => (QUESTION, 1),
            b'.' if next == b'.' && self.peek(1) == b'<' => (RANGE_UNTIL, 3),
            b'.' if next == b'.' => (RANGE, 2),
            b'.' => (DOT, 1),
            b':' if next == b':' => (COLON2, 2),
            b':' => (COLON, 1),
            b'=' if next == b'=' && self.peek(1) == b'=' => (EQ3, 3),
            b'=' if next == b'=' => (EQ2, 2),
            b'=' => (EQ, 1),
            b'>' if next == b'=' => (GT_EQ, 2),
            b'>' => (GT, 1),
            b'<' if next == b'=' => (LT_EQ, 2),
            b'<' => (LT, 1),
            b'!' if next == b'=' && self.peek(1) == b'=' => (NEQ2, 3),
            b'!' if next == b'=' => (NEQ, 2),
            b'!' if next == b'!' => (BANG2, 2),
            b'!' if next == b'i' && matches!(self.peek(1), b'n' | b's') && !is_part(self.peek(2)) => {
                (if self.peek(1) == b'n' { NOT_IN } else { NOT_IS }, 3)
            }
            b'!' => (BANG, 1),
            b'&' if next == b'&' => (AMP2, 2),
            b'&' => (AMP, 1),
            b'|' if next == b'|' => (PIPE2, 2),
            b'+' if next == b'+' => (PLUS2, 2),
            b'+' if next == b'=' => (PLUS_EQ, 2),
            b'+' => (PLUS, 1),
            b'-' if next == b'-' => (MINUS2, 2),
            b'-' if next == b'=' => (MINUS_EQ, 2),
            b'-' if next == b'>' => (ARROW, 2),
            b'-' => (MINUS, 1),
            b'*' if next == b'=' => (STAR_EQ, 2),
            b'*' => (STAR, 1),
            b'/' if next == b'=' => (SLASH_EQ, 2),
            b'/' => (SLASH, 1),
            b'%' if next == b'=' => (PERCENT_EQ, 2),
            b'%' => (PERCENT, 1),
            _ => {
                self.error(start, start + 1, "illegal character");
                (SyntaxKind::UNKNOWN, 1)
            }
        };
        self.pos = start + len;
        kind
    }

    /// A `}` closes the template it is in, unless a `{` opened inside the template is still
    /// open. One unclosed `(` or `[` in the template is skipped, as for other brackets.
    fn closing_brace(&self) -> SyntaxKind {
        if self.modes.last() != Some(&Mode::Template) {
            return R_BRACE;
        }
        let kinds = &self.tokens.kinds;
        let depth = self.brackets.len();
        let at = |back: usize| depth.checked_sub(back).map(|i| kinds[self.brackets[i] as usize]);
        match (at(1), at(2)) {
            (Some(TEMPLATE_START), _) | (Some(L_PAREN | L_BRACK), Some(TEMPLATE_START)) => TEMPLATE_END,
            _ => R_BRACE,
        }
    }

    fn identifier(&mut self, start: usize) -> SyntaxKind {
        let mut ascii = true;
        loop {
            self.pos = PART.run(self.src, self.pos);
            if self.peek(0) < 0x80 {
                break;
            }
            if let Some((c, len)) = decode(self.src, self.pos)
                && c.is_alphanumeric()
            {
                ascii = false;
                self.pos += len;
            } else {
                break;
            }
        }
        if !ascii {
            return IDENT;
        }
        let word = &self.src[start..self.pos];
        match keyword(word) {
            Some(AS_KW) if self.peek(0) == b'?' => {
                self.pos += 1;
                AS_SAFE
            }
            Some(kind) => kind,
            None => IDENT,
        }
    }

    /// A name in backquotes, which may hold any character but a line break and a backquote.
    fn quoted_identifier(&mut self, start: usize) -> SyntaxKind {
        let rest = &self.src[self.pos..];
        match rest.iter().position(|&b| matches!(b, b'`' | b'\n' | b'\r')) {
            Some(at) if rest[at] == b'`' => self.pos += at + 1,
            found => {
                self.pos += found.unwrap_or(rest.len());
                self.error(start, self.pos, "unclosed backquoted name");
            }
        }
        IDENT
    }

    /// A token starting with a byte outside ASCII: an identifier, or an unknown character.
    fn non_ascii(&mut self, start: usize) -> SyntaxKind {
        match decode(self.src, start) {
            Some((c, len)) if c.is_alphabetic() => {
                self.pos = start + len;
                self.identifier(start)
            }
            Some((_, len)) => {
                self.pos = start + len;
                self.error(start, self.pos, "illegal character");
                SyntaxKind::UNKNOWN
            }
            None => {
                while self.pos < self.src.len() && self.src[self.pos] & 0xc0 == 0x80 {
                    self.pos += 1;
                }
                self.error(start, self.pos, "invalid UTF-8");
                SyntaxKind::UNKNOWN
            }
        }
    }

    /// A number: decimal, hexadecimal or binary, with underscores, an exponent and the
    /// suffixes `L`, `u`, `uL`, `f` and `F`. `1.` is not a number with a fraction: the dot
    /// starts a member access, as in `1.toString()`.
    fn number(&mut self, start: usize) -> SyntaxKind {
        let src = self.src;
        let digits = |at: &mut usize, ok: fn(u8) -> bool| {
            while *at < src.len() && (ok(src[*at]) || src[*at] == b'_') {
                *at += 1;
            }
        };
        let mut at = start;
        let mut float = false;
        let radix = src[start] == b'0' && matches!(src.get(start + 1), Some(b'x' | b'X' | b'b' | b'B'));
        if radix {
            at += 2;
            let hex = matches!(src[start + 1], b'x' | b'X');
            digits(&mut at, if hex { |b: u8| b.is_ascii_hexdigit() } else { |b: u8| b == b'0' || b == b'1' });
        } else {
            digits(&mut at, |b| b.is_ascii_digit());
            if at < src.len() && src[at] == b'.' && src.get(at + 1).is_some_and(u8::is_ascii_digit) {
                float = true;
                at += 1;
                digits(&mut at, |b| b.is_ascii_digit());
            }
            if matches!(src.get(at), Some(b'e' | b'E')) {
                let mut exp = at + 1;
                if matches!(src.get(exp), Some(b'+' | b'-')) {
                    exp += 1;
                }
                if src.get(exp).is_some_and(u8::is_ascii_digit) {
                    float = true;
                    at = exp;
                    digits(&mut at, |b| b.is_ascii_digit());
                }
            }
        }
        match src.get(at) {
            Some(b'f' | b'F') if !radix => {
                float = true;
                at += 1;
            }
            Some(b'u' | b'U') if !float => {
                at += 1;
                if src.get(at) == Some(&b'L') {
                    at += 1;
                }
            }
            Some(b'L') if !float => at += 1,
            _ => {}
        }
        // Letters or digits right after a number make it malformed, as in `1abc`.
        let end = at + src[at..].iter().take_while(|&&b| is_part(b)).count();
        if end > at {
            self.error(start, end, "malformed number");
        }
        self.pos = end;
        if float { FLOAT_LITERAL } else { INT_LITERAL }
    }

    /// A character literal; its closing quote is looked for on the same line.
    fn char_literal(&mut self, start: usize) -> SyntaxKind {
        let rest = &self.src[self.pos..];
        let mut at = 0;
        if rest.first() == Some(&b'\\') {
            at += 2;
        }
        while at < rest.len() && !matches!(rest[at], b'\'' | b'\n' | b'\r') {
            at += 1;
        }
        if at < rest.len() && rest[at] == b'\'' {
            self.pos += at + 1;
            if at == 0 {
                self.error(start, self.pos, "empty character literal");
            }
        } else {
            self.pos += at.min(rest.len());
            self.error(start, self.pos, "unclosed character literal");
        }
        CHAR_LITERAL
    }

    /// A `"` or `"""` outside a string, at `quote` after a prefix of `dollars` dollar signs
    /// if there is one: a whole literal when the string has no templates, else its start,
    /// after which the lexer is in the string.
    fn string_start(&mut self, start: usize, quote: usize, dollars: usize) -> SyntaxKind {
        let raw = self.src[quote..].starts_with(b"\"\"\"");
        let open = quote - start + if raw { 3 } else { 1 };
        match scan_string(self.src, start + open, raw, dollars) {
            Scan::End(end) => {
                self.pos = end;
                STRING_LITERAL
            }
            Scan::Unclosed(end) => {
                self.pos = end;
                self.error(start, end, "unclosed string");
                STRING_LITERAL
            }
            Scan::Template => {
                self.pos = start + open;
                self.modes.push(Mode::String { raw, dollars });
                STRING_START
            }
        }
    }

    /// Lexes the next piece of a string: content, a template or the end.
    fn string_body(&mut self, raw: bool, dollars: usize) {
        let start = self.pos;
        let src = self.src;
        let mut at = start;
        let content = |lexer: &mut Self, end: usize| {
            if end > start {
                lexer.push(STRING_CONTENT, start);
                lexer.pos = end;
            }
        };
        while at < src.len() {
            match src[at] {
                b'\\' if !raw => at = (at + escape_len(src, at)).min(src.len()),
                b'"' if !raw => {
                    content(self, at);
                    self.push(STRING_END, at);
                    self.pos = at + 1;
                    self.modes.pop();
                    return;
                }
                b'"' if src[at..].starts_with(b"\"\"\"") => {
                    let run = src[at..].iter().take_while(|&&b| b == b'"').count();
                    let end = at + run - 3;
                    content(self, end);
                    self.push(STRING_END, end);
                    self.pos = end + 3;
                    self.modes.pop();
                    return;
                }
                b'\n' | b'\r' if !raw => {
                    content(self, at);
                    self.pos = at;
                    self.error(start, at, "unclosed string");
                    self.modes.pop();
                    return;
                }
                b'$' => {
                    let Some((template, after)) = template_at(src, at, dollars) else {
                        at += src[at..].iter().take_while(|&&b| b == b'$').count();
                        continue;
                    };
                    content(self, template);
                    if src[after] == b'{' {
                        self.push(TEMPLATE_START, template);
                        self.pos = after + 1;
                        self.modes.push(Mode::Template);
                        return;
                    }
                    self.push(DOLLAR, template);
                    self.pos = after;
                    let name = self.pos;
                    let kind = match self.identifier_in_template() {
                        THIS_KW => THIS_KW,
                        _ => IDENT,
                    };
                    let end = self.pos;
                    self.push(kind, name);
                    self.pos = end;
                    return;
                }
                _ => at += 1,
            }
        }
        content(self, at);
        self.pos = at;
        self.error(start, at, "unclosed string");
        self.modes.pop();
    }

    /// The name after `$` in a string, whose kind matters only for `this`.
    fn identifier_in_template(&mut self) -> SyntaxKind {
        let start = self.pos;
        let len = if self.src[start] < 0x80 { 1 } else { decode(self.src, start).map_or(1, |(_, len)| len) };
        self.pos += len;
        self.identifier(start)
    }
}

/// How a string ends, scanned from after its opening quotes.
enum Scan {
    /// After the closing quotes, at this offset.
    End(usize),
    /// At a line break or the end of the text, without closing quotes.
    Unclosed(usize),
    /// It has a template.
    Template,
}

fn scan_string(src: &[u8], from: usize, raw: bool, dollars: usize) -> Scan {
    let mut at = from;
    while at < src.len() {
        match src[at] {
            b'\\' if !raw => at += escape_len(src, at),
            b'"' if !raw => return Scan::End(at + 1),
            b'"' if src[at..].starts_with(b"\"\"\"") => {
                let run = src[at..].iter().take_while(|&&b| b == b'"').count();
                return Scan::End(at + run);
            }
            b'\n' | b'\r' if !raw => return Scan::Unclosed(at),
            b'$' if template_at(src, at, dollars).is_some() => return Scan::Template,
            b'$' => at += src[at..].iter().take_while(|&&b| b == b'$').count(),
            _ => at += 1,
        }
    }
    Scan::Unclosed(src.len())
}

/// For a run of `$` at `at` in a string whose templates start with `dollars` of them: the
/// offset of the template's first `$` and of the `{` or name after the run, if the run is
/// long enough and a `{` or a name follows. Dollar signs before the template are content.
fn template_at(src: &[u8], at: usize, dollars: usize) -> Option<(usize, usize)> {
    let run = src[at..].iter().take_while(|&&b| b == b'$').count();
    let after = at + run;
    let opens = src.get(after) == Some(&b'{') || starts_name(src, after);
    (run >= dollars && opens).then_some((after - dollars, after))
}

/// The length of an escape from its backslash at `at`, a line break after it left out.
fn escape_len(src: &[u8], at: usize) -> usize {
    if matches!(src.get(at + 1), Some(b'\n' | b'\r')) { 1 } else { 2 }
}

/// Whether a name starts at `at`: a letter or an underscore.
fn starts_name(src: &[u8], at: usize) -> bool {
    match src.get(at) {
        Some(&b) if b < 0x80 => b.is_ascii_alphabetic() || b == b'_',
        Some(_) => decode(src, at).is_some_and(|(c, _)| c.is_alphabetic()),
        None => false,
    }
}

/// Whether an ASCII byte can continue a name.
fn is_part(byte: u8) -> bool {
    PART.contains(byte)
}

/// The ASCII bytes of identifiers after the first: letters, digits and `_`.
const PART: ByteSet = ByteSet::word(b"");

/// The character at `at` and its length in bytes, if the bytes there are valid UTF-8.
fn decode(src: &[u8], at: usize) -> Option<(char, usize)> {
    let first = *src.get(at)?;
    let len = match first {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return None,
    };
    let bytes = src.get(at..at + len)?;
    let c = std::str::from_utf8(bytes).ok()?.chars().next()?;
    Some((c, len))
}

/// The end of the line that contains `start`: the offset of its line break, or of the end.
fn line_end(src: &[u8], start: usize) -> usize {
    find_any3(*b"\n\r\n", src, start).unwrap_or(src.len())
}
