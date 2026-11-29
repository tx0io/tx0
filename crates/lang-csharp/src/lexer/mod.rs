//! The lexer, after "Lexical structure" in the C# language specification.
//!
//! The lexer reads the text in one pass and reports every piece at its offset. Every byte
//! ends up in a token or a trivia piece. Malformed literals keep their extent and get an
//! error, and bytes that start no token become `UNKNOWN` tokens.
//!
//! Preprocessor directives are trivia, and so is the text of branches of `#if` that are
//! not read (see [`directives`]). Interpolated strings are split into their text and the
//! tokens of their holes, which may hold any expression, nested strings included; a stack
//! of open strings tells whether the lexer is in text, in a hole or in a format specifier.
//!
//! Beside the tokens, the lexer records what the parser needs to decide between readings
//! without looking far ahead: which tokens follow the previous one without trivia, which
//! contextual keyword an identifier spells, where each bracket is closed, and where each
//! `<` that may open type arguments is closed.

mod chars;
mod directives;

use tx0_syntax::{Lexed, SyntaxKind, TokenSet, TriviaClass};

use self::chars::{decode, is_ascii_part, is_ident_part, is_ident_start, is_space, line_end, run_of};
use self::directives::Conditionals;
use crate::kind::*;

/// The token follows the previous one without trivia between them.
pub(crate) const JOINED: u8 = 1;

/// What the parser needs to know about the tokens beyond what the tree holds. Indices are
/// token indices, EOF included.
#[derive(Debug, Default)]
pub(crate) struct Tokens {
    pub(crate) kinds: Vec<SyntaxKind>,
    pub(crate) flags: Vec<u8>,
    /// For an identifier, the contextual keyword it spells (see [`contextual`]), or zero.
    pub(crate) contextual: Vec<u8>,
    /// For a `(`, `[` or `{`, the index of the bracket that closes it. For a `<`, the index
    /// of the `>` that closes it if everything between them can be part of type
    /// arguments, as in `Dictionary<K, List<V>>`. `u32::MAX` for other tokens and where
    /// there is no closer.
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
        trivia_mark: 0,
        strings: Vec::new(),
        conditionals: Conditionals::default(),
    };
    let estimate = text.len() / 4 + 16;
    lexer.tokens.kinds.reserve(estimate);
    lexer.tokens.flags.reserve(estimate);
    lexer.tokens.contextual.reserve(estimate);
    lexer.tokens.closers.reserve(estimate);
    lexer.run();
    (lexer.out, lexer.tokens)
}

/// Where the lexer is inside an interpolated string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Text,
    Hole,
    Format,
}

/// An interpolated string that is open.
#[derive(Clone, Copy, Debug)]
struct Interpolated {
    verbatim: bool,
    /// The number of quotes of a raw string, zero for others.
    quotes: usize,
    /// The number of `$`, which is the number of braces that open and close a hole.
    dollars: usize,
    /// Brackets open inside the current hole.
    depth: u32,
    state: State,
}

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    out: Lexed,
    tokens: Tokens,
    /// Indices of the open `(`, `[` and `{`.
    brackets: Vec<u32>,
    /// Indices of the `<` that may open type arguments and are not closed yet, with the
    /// number of brackets open at each.
    angles: Vec<(u32, usize)>,
    /// Number of trivia pieces when the last token was pushed.
    trivia_mark: usize,
    strings: Vec<Interpolated>,
    conditionals: Conditionals,
}

impl Lexer<'_> {
    fn run(&mut self) {
        if self.src.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
        loop {
            match self.strings.last().map(|s| s.state) {
                Some(State::Text) => {
                    self.interpolated_text();
                    continue;
                }
                Some(State::Format) => {
                    self.format_specifier();
                    continue;
                }
                _ => {}
            }
            self.trivia();
            if self.pos >= self.src.len() {
                break;
            }
            let start = self.pos;
            let (kind, contextual) = self.token();
            self.push(kind, start, contextual);
        }
        if !self.strings.is_empty() {
            self.out.error(self.src.len(), self.src.len(), "unclosed interpolated string");
        }
        if self.conditionals.unclosed() {
            self.out.error(self.src.len(), self.src.len(), "`#endif` expected");
        }
        self.tokens.unbalanced |= !self.brackets.is_empty();
        let joined = !self.tokens.kinds.is_empty() && self.out.trivia_pieces().len() == self.trivia_mark;
        self.out.finish(self.src.len());
        self.tokens.kinds.push(SyntaxKind::EOF);
        self.tokens.flags.push(if joined { JOINED } else { 0 });
        self.tokens.contextual.push(0);
        self.tokens.closers.push(u32::MAX);
    }

    fn push(&mut self, kind: SyntaxKind, start: usize, contextual: u8) {
        let joined = !self.tokens.kinds.is_empty() && self.out.trivia_pieces().len() == self.trivia_mark;
        self.out.token(kind, start);
        self.trivia_mark = self.out.trivia_pieces().len();
        let index = self.next_index();
        self.tokens.kinds.push(kind);
        self.tokens.flags.push(if joined { JOINED } else { 0 });
        self.tokens.contextual.push(contextual);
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

    /// Matches `<` and `>` across the tokens that can appear in type arguments. Any other
    /// token ends the chance that an open `<` starts type arguments.
    fn match_angles(&mut self, kind: SyntaxKind, index: u32) {
        const INSIDE: TokenSet = PREDEFINED_TYPES.union(TokenSet::new(&[
            IDENT,
            COMMA,
            DOT,
            COLON2,
            QUESTION,
            L_BRACK,
            R_BRACK,
            STAR,
            L_PAREN,
            R_PAREN,
            IN_KW,
            OUT_KW,
            DELEGATE_KW,
            REF_KW,
            READONLY_KW,
        ]));
        let depth = self.brackets.len();
        if kind == LT {
            self.angles.push((index, depth));
            return;
        }
        // A bracket closed that was open before the `<`: `(a < b), c > d` has no type
        // arguments.
        while self.angles.last().is_some_and(|&(_, at)| at > depth) {
            self.angles.pop();
        }
        if self.angles.is_empty() {
            return;
        }
        match kind {
            GT => {
                if self.angles.last().is_some_and(|&(_, at)| at == depth) {
                    let (open, _) = self.angles.pop().expect("an angle is open");
                    self.tokens.closers[open as usize] = index;
                } else {
                    self.angles.clear();
                }
            }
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

    fn trivia_piece(&mut self, kind: SyntaxKind, class: TriviaClass, start: usize) {
        self.out.trivia(kind, class, start);
    }

    /// Lexes trivia up to the next token.
    fn trivia(&mut self) {
        while let Some(&byte) = self.src.get(self.pos) {
            let start = self.pos;
            match byte {
                b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c => {
                    let rest = &self.src[start..];
                    let len = rest
                        .iter()
                        .position(|&b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
                        .unwrap_or(rest.len());
                    self.pos += len;
                    self.trivia_piece(WHITESPACE, TriviaClass::Whitespace, start);
                }
                b'/' if self.peek(1) == b'/' => {
                    let doc = self.peek(2) == b'/' && self.peek(3) != b'/';
                    self.pos = line_end(self.src, start);
                    self.trivia_piece(
                        if doc { DOC_COMMENT } else { LINE_COMMENT },
                        TriviaClass::Comment,
                        start,
                    );
                }
                b'/' if self.peek(1) == b'*' => {
                    let kind = if self.peek(2) == b'*' && self.peek(3) != b'/' {
                        DOC_COMMENT
                    } else {
                        BLOCK_COMMENT
                    };
                    if let Some(end) = chars::comment_end(self.src, start + 2) {
                        self.pos = end + 2;
                    } else {
                        self.pos = self.src.len();
                        self.error(start, self.pos, "unclosed comment");
                    }
                    self.trivia_piece(kind, TriviaClass::Comment, start);
                }
                b'#' if self.first_on_line(start) => {
                    self.directive(start);
                    if !self.conditionals.active() {
                        self.skip_inactive();
                    }
                }
                0x80.. => match decode(self.src, start) {
                    Some((c, len)) if is_space(c) => {
                        self.pos += len;
                        self.trivia_piece(WHITESPACE, TriviaClass::Whitespace, start);
                    }
                    _ => break,
                },
                // The control character SUB may end a file.
                0x1a if start + 1 == self.src.len() => {
                    self.pos += 1;
                    self.trivia_piece(WHITESPACE, TriviaClass::Whitespace, start);
                }
                _ => break,
            }
        }
    }

    /// Whether only blanks stand between the start of the line and `at`.
    fn first_on_line(&self, at: usize) -> bool {
        let before = &self.src[..at];
        let before = before.strip_prefix("\u{feff}".as_bytes()).unwrap_or(before);
        before.iter().rev().find(|&&b| b != b' ' && b != b'\t').is_none_or(|&b| b == b'\n' || b == b'\r')
    }

    /// Lexes a directive line from its `#`, without its line break, and applies it.
    fn directive(&mut self, start: usize) {
        let end = line_end(self.src, start);
        self.trivia_piece(DIRECTIVE, TriviaClass::Directive, start);
        self.pos = end;
        let (kind, rest) = directives::split(&self.src[start + 1..end]);
        if let Some(problem) = self.conditionals.apply(kind, rest) {
            self.error(start, end, problem);
        }
    }

    /// Skips lines that are not read, from the end of a directive line, until a directive
    /// makes the text read again or the file ends. Runs of such lines become `INACTIVE`
    /// pieces; directive lines among them are lexed as directives, so that nested groups
    /// are followed.
    fn skip_inactive(&mut self) {
        while !self.conditionals.active() && self.pos < self.src.len() {
            // The line break after the directive.
            let start = self.pos;
            self.pos = chars::next_line(self.src, start);
            if self.pos > start {
                self.trivia_piece(WHITESPACE, TriviaClass::Whitespace, start);
            }
            let block = self.pos;
            loop {
                if self.pos >= self.src.len() {
                    if self.pos > block {
                        self.trivia_piece(INACTIVE, TriviaClass::Comment, block);
                    }
                    return;
                }
                let line = self.pos;
                let blanks = self.src[line..].iter().take_while(|&&b| b == b' ' || b == b'\t').count();
                if self.src.get(line + blanks) == Some(&b'#') {
                    if line > block {
                        self.trivia_piece(INACTIVE, TriviaClass::Comment, block);
                    }
                    if blanks > 0 {
                        self.trivia_piece(WHITESPACE, TriviaClass::Whitespace, line);
                    }
                    self.directive(line + blanks);
                    break;
                }
                self.pos = chars::next_line(self.src, line);
            }
        }
    }

    /// Lexes one significant token, and returns its kind and contextual keyword.
    fn token(&mut self) -> (SyntaxKind, u8) {
        let start = self.pos;
        let byte = self.src[start];
        self.pos += 1;
        let next = self.peek(0);
        let (kind, len) = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => return self.identifier(start, false),
            b'\\' if self.escape_len(start) > 0 => return self.identifier(start, false),
            b'@' if next == b'"' => return (self.verbatim_string(start + 2), 0),
            b'@' if next == b'$' => return (self.interpolated_start(start), 0),
            b'@' => return self.verbatim_identifier(start),
            b'$' => return (self.interpolated_start(start), 0),
            0x80.. => return self.non_ascii(start),
            b'0'..=b'9' => return (self.number(start), 0),
            b'.' if next.is_ascii_digit() => return (self.number(start), 0),
            b'"' => return (self.string(start), 0),
            b'\'' => return (self.char_literal(start), 0),
            b'{' => {
                self.enter_bracket();
                (L_BRACE, 1)
            }
            b'}' => {
                if self.closes_hole() {
                    return (self.hole_close(start), 0);
                }
                self.leave_bracket();
                (R_BRACE, 1)
            }
            b'(' | b'[' => {
                self.enter_bracket();
                (if byte == b'(' { L_PAREN } else { L_BRACK }, 1)
            }
            b')' | b']' => {
                self.leave_bracket();
                (if byte == b')' { R_PAREN } else { R_BRACK }, 1)
            }
            b';' => (SEMICOLON, 1),
            b',' => (COMMA, 1),
            b'~' => (TILDE, 1),
            b'.' if next == b'.' => (DOT2, 2),
            b'.' => (DOT, 1),
            b':' if next == b':' => (COLON2, 2),
            b':' => {
                if self.starts_format() {
                    self.strings.last_mut().expect("a string is open").state = State::Format;
                }
                (COLON, 1)
            }
            b'?' if next == b'?' && self.peek(1) == b'=' => (QUESTION2_EQ, 3),
            b'?' if next == b'?' => (QUESTION2, 2),
            b'?' => (QUESTION, 1),
            b'=' if next == b'=' => (EQ2, 2),
            b'=' if next == b'>' => (FAT_ARROW, 2),
            b'=' => (EQ, 1),
            b'>' => (GT, 1),
            b'<' if next == b'<' && self.peek(1) == b'=' => (LT2_EQ, 3),
            b'<' if next == b'<' => (LT2, 2),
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
            b'^' if next == b'=' => (CARET_EQ, 2),
            b'^' => (CARET, 1),
            b'%' if next == b'=' => (PERCENT_EQ, 2),
            b'%' => (PERCENT, 1),
            _ => {
                self.error(start, start + 1, "unexpected character");
                (SyntaxKind::UNKNOWN, 1)
            }
        };
        self.pos = start + len;
        (kind, 0)
    }

    /// Inside a hole, counts a bracket that opens.
    fn enter_bracket(&mut self) {
        if let Some(s) = self.strings.last_mut() {
            s.depth += 1;
        }
    }

    fn leave_bracket(&mut self) {
        if let Some(s) = self.strings.last_mut() {
            s.depth = s.depth.saturating_sub(1);
        }
    }

    /// Whether a `}` here closes the hole of an interpolated string.
    fn closes_hole(&self) -> bool {
        self.strings.last().is_some_and(|s| s.state == State::Hole && s.depth == 0)
    }

    /// Whether a `:` here starts the format specifier of a hole.
    fn starts_format(&self) -> bool {
        self.strings.last().is_some_and(|s| s.state == State::Hole && s.depth == 0)
    }

    /// The `}` (or, in a raw string with several `$`, the braces) that close a hole.
    fn hole_close(&mut self, start: usize) -> SyntaxKind {
        let s = self.strings.last_mut().expect("a string is open");
        s.state = State::Text;
        let wanted = s.dollars.max(1);
        let run = run_of(self.src, start, b'}');
        if run < wanted {
            self.error(start, start + run, "the hole is closed by too few braces");
        }
        self.pos = start + run.min(wanted);
        INTERP_CLOSE
    }

    fn identifier(&mut self, start: usize, verbatim: bool) -> (SyntaxKind, u8) {
        self.pos = start;
        let mut ascii = true;
        while let Some(&byte) = self.src.get(self.pos) {
            if byte < 0x80 {
                if is_ascii_part(byte) {
                    self.pos += 1;
                } else if byte == b'\\' && self.escape_len(self.pos) > 0 {
                    ascii = false;
                    self.pos += self.escape_len(self.pos);
                } else {
                    break;
                }
            } else if let Some((c, len)) = decode(self.src, self.pos)
                && is_ident_part(c)
            {
                ascii = false;
                self.pos += len;
            } else {
                break;
            }
        }
        if verbatim || !ascii {
            return (IDENT, 0);
        }
        let word = &self.src[start..self.pos];
        match keyword(word) {
            Some(kind) => (kind, 0),
            None => (IDENT, contextual_keyword(word)),
        }
    }

    /// The length of a Unicode escape `\uXXXX` or `\UXXXXXXXX` at `at`, or zero.
    fn escape_len(&self, at: usize) -> usize {
        let digits = match self.src.get(at + 1) {
            Some(b'u') => 4,
            Some(b'U') => 8,
            _ => return 0,
        };
        let hex = self.src.get(at + 2..at + 2 + digits);
        if hex.is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit)) { digits + 2 } else { 0 }
    }

    /// `@name`, an identifier that is never a keyword.
    fn verbatim_identifier(&mut self, start: usize) -> (SyntaxKind, u8) {
        let next = self.peek(0);
        let starts = next.is_ascii_alphabetic()
            || next == b'_'
            || (next >= 0x80 && decode(self.src, self.pos).is_some_and(|(c, _)| is_ident_start(c)));
        if !starts {
            self.error(start, self.pos, "unexpected character");
            return (SyntaxKind::UNKNOWN, 0);
        }
        let (_, _) = self.identifier(start + 1, true);
        (IDENT, 0)
    }

    /// A token starting with a byte outside ASCII: an identifier, or an unknown character.
    fn non_ascii(&mut self, start: usize) -> (SyntaxKind, u8) {
        match decode(self.src, start) {
            Some((c, _)) if is_ident_start(c) => self.identifier(start, false),
            Some((_, len)) => {
                self.pos = start + len;
                self.error(start, self.pos, "unexpected character");
                (SyntaxKind::UNKNOWN, 0)
            }
            None => {
                while self.pos < self.src.len() && self.src[self.pos] & 0xc0 == 0x80 {
                    self.pos += 1;
                }
                self.error(start, self.pos, "invalid UTF-8");
                (SyntaxKind::UNKNOWN, 0)
            }
        }
    }

    fn number(&mut self, start: usize) -> SyntaxKind {
        self.pos = start;
        let digits = |lexer: &mut Self, ok: fn(u8) -> bool| {
            while lexer.src.get(lexer.pos).is_some_and(|&b| ok(b) || b == b'_') {
                lexer.pos += 1;
            }
        };
        let mut real = false;
        let lower = self.peek(1) | 0x20;
        if self.peek(0) == b'0' && (lower == b'x' || lower == b'b') {
            self.pos += 2;
            if lower == b'x' {
                digits(self, |b| b.is_ascii_hexdigit());
            } else {
                digits(self, |b| b == b'0' || b == b'1');
            }
        } else {
            digits(self, |b| b.is_ascii_digit());
            if self.peek(0) == b'.' && self.peek(1).is_ascii_digit() {
                real = true;
                self.pos += 1;
                digits(self, |b| b.is_ascii_digit());
            }
            if self.peek(0) | 0x20 == b'e' {
                let sign = usize::from(matches!(self.peek(1), b'+' | b'-'));
                if self.peek(1 + sign).is_ascii_digit() {
                    real = true;
                    self.pos += 1 + sign;
                    digits(self, |b| b.is_ascii_digit());
                }
            }
            if matches!(self.peek(0) | 0x20, b'f' | b'd' | b'm') {
                real = true;
                self.pos += 1;
            }
        }
        if !real {
            // Integer suffixes: `u`, `l`, `ul`, `lu` in any case.
            let first = self.peek(0) | 0x20;
            if first == b'u' || first == b'l' {
                self.pos += 1;
                let second = self.peek(0) | 0x20;
                if (second == b'u' || second == b'l') && second != first {
                    self.pos += 1;
                }
            }
        }
        let tail = self.src[self.pos..].iter().take_while(|&&b| is_ascii_part(b)).count();
        if tail > 0 {
            self.error(start, self.pos + tail, "malformed number");
            self.pos += tail;
        }
        if real { REAL_LITERAL } else { INT_LITERAL }
    }

    fn char_literal(&mut self, start: usize) -> SyntaxKind {
        // `start` is the opening quote, already consumed.
        match self.peek(0) {
            b'\\' => {
                let len = match self.peek(1) {
                    b'x' => {
                        2 + self.src[self.pos + 2..]
                            .iter()
                            .take(4)
                            .take_while(|b| b.is_ascii_hexdigit())
                            .count()
                    }
                    b'u' => 6,
                    b'U' => 10,
                    _ => 2,
                };
                self.pos = (self.pos + len).min(self.src.len());
            }
            b'\'' | b'\n' | b'\r' | 0 => {}
            _ => self.pos += decode(self.src, self.pos).map_or(1, |(_, len)| len),
        }
        if self.peek(0) == b'\'' {
            self.pos += 1;
        } else {
            // Up to the next quote on the line, found in the same pass as the end of the line,
            // so that many malformed literals on one long line do not each scan it to its end.
            let rest = &self.src[self.pos..];
            let stop = rest.iter().position(|&b| matches!(b, b'\'' | b'\n' | b'\r')).unwrap_or(rest.len());
            self.pos += if rest.get(stop) == Some(&b'\'') { stop + 1 } else { stop };
            self.error(start, self.pos, "malformed character literal");
        }
        CHAR_LITERAL
    }

    /// A string starting at the quote at `start`: regular or raw.
    fn string(&mut self, start: usize) -> SyntaxKind {
        let quotes = run_of(self.src, start, b'"');
        if quotes >= 3 {
            return self.raw_string(start, quotes);
        }
        self.pos = start + 1;
        loop {
            match self.src.get(self.pos) {
                Some(b'"') => {
                    self.pos += 1;
                    break;
                }
                Some(b'\\') if !matches!(self.peek(1), b'\n' | b'\r') => self.pos += 2,
                Some(b'\n' | b'\r') | None => {
                    self.pos = self.pos.min(self.src.len());
                    self.error(start, self.pos, "unclosed string");
                    return STRING_LITERAL;
                }
                Some(_) => self.pos += 1,
            }
        }
        self.pos = self.pos.min(self.src.len());
        self.utf8_suffix();
        STRING_LITERAL
    }

    /// A verbatim string whose text starts at `from`.
    fn verbatim_string(&mut self, from: usize) -> SyntaxKind {
        let start = from - 2;
        self.pos = from;
        loop {
            match chars::memchr(b'"', self.src, self.pos) {
                Some(at) if self.src.get(at + 1) == Some(&b'"') => self.pos = at + 2,
                Some(at) => {
                    self.pos = at + 1;
                    break;
                }
                None => {
                    self.pos = self.src.len();
                    self.error(start, self.pos, "unclosed string");
                    return STRING_LITERAL;
                }
            }
        }
        self.utf8_suffix();
        STRING_LITERAL
    }

    /// A raw string of `quotes` quotes at `start`. It ends at the next run of as many
    /// quotes; a longer run there is an error.
    fn raw_string(&mut self, start: usize, quotes: usize) -> SyntaxKind {
        self.pos = start + quotes;
        loop {
            let Some(at) = chars::memchr(b'"', self.src, self.pos) else {
                self.pos = self.src.len();
                self.error(start, self.pos, "unclosed raw string");
                return STRING_LITERAL;
            };
            let run = run_of(self.src, at, b'"');
            self.pos = at + run;
            if run >= quotes {
                if run > quotes {
                    self.error(at, at + run, "too many quotes end the raw string");
                }
                break;
            }
        }
        self.utf8_suffix();
        STRING_LITERAL
    }

    /// The suffix `u8` of a UTF-8 string literal.
    fn utf8_suffix(&mut self) {
        if self.peek(0) | 0x20 == b'u' && self.peek(1) == b'8' && !is_ascii_part(self.peek(2)) {
            self.pos += 2;
        }
    }

    /// The start of an interpolated string at `start`: `$"`, `$@"`, `@$"` or `$"""` with any
    /// number of `$`. Opens the string for the text that follows.
    fn interpolated_start(&mut self, start: usize) -> SyntaxKind {
        let mut at = start;
        let mut verbatim = false;
        if self.src[at] == b'@' {
            verbatim = true;
            at += 1;
        }
        let dollars = run_of(self.src, at, b'$');
        at += dollars;
        if !verbatim && self.src.get(at) == Some(&b'@') {
            verbatim = true;
            at += 1;
        }
        let quotes = run_of(self.src, at, b'"');
        if dollars == 0 || quotes == 0 {
            self.pos = at.max(start + 1);
            self.error(start, self.pos, "unexpected character");
            return SyntaxKind::UNKNOWN;
        }
        let raw = !verbatim && quotes >= 3;
        let used = if raw { quotes } else { 1 };
        self.pos = at + used;
        if dollars > 1 && !raw {
            self.error(start, self.pos, "several `$` need a raw string");
        }
        self.strings.push(Interpolated {
            verbatim,
            quotes: if raw { quotes } else { 0 },
            dollars,
            depth: 0,
            state: State::Text,
        });
        INTERP_START
    }

    /// Text of an interpolated string up to its next hole or its end, followed by the token
    /// that opens the hole or ends the string.
    fn interpolated_text(&mut self) {
        // What ends the text: a hole of `n` braces, the end of the string of `n` bytes, or a
        // line break or the end of the file, which leave the string unclosed.
        enum Stop {
            Hole(usize),
            End(usize),
            Unclosed,
        }
        let s = *self.strings.last().expect("a string is open");
        let start = self.pos;
        let mut at = start;
        let stop = loop {
            let Some(&byte) = self.src.get(at) else { break Stop::Unclosed };
            match byte {
                b'\\' if s.quotes == 0 && !s.verbatim => {
                    at = (at + 2).min(self.src.len());
                }
                b'"' if s.quotes > 0 => {
                    let run = run_of(self.src, at, b'"');
                    if run >= s.quotes {
                        break Stop::End(run);
                    }
                    at += run;
                }
                b'"' if s.verbatim && self.src.get(at + 1) == Some(&b'"') => at += 2,
                b'"' => break Stop::End(1),
                b'{' if s.quotes > 0 => {
                    let run = run_of(self.src, at, b'{');
                    if run >= s.dollars {
                        at += run - s.dollars;
                        break Stop::Hole(s.dollars);
                    }
                    at += run;
                }
                b'{' if self.src.get(at + 1) == Some(&b'{') => at += 2,
                b'{' => break Stop::Hole(1),
                b'}' if s.quotes == 0 && self.src.get(at + 1) == Some(&b'}') => at += 2,
                b'\n' | b'\r' if s.quotes == 0 && !s.verbatim => break Stop::Unclosed,
                _ => at += 1,
            }
        };
        if at > start {
            self.pos = at;
            self.push(INTERP_TEXT, start, 0);
        }
        self.pos = at;
        match stop {
            Stop::Hole(len) => {
                self.pos = at + len;
                self.push(INTERP_OPEN, at, 0);
                let s = self.strings.last_mut().expect("a string is open");
                s.state = State::Hole;
                s.depth = 0;
            }
            Stop::End(run) => {
                let len = if s.quotes > 0 { run } else { 1 };
                if s.quotes > 0 && run > s.quotes {
                    self.error(at, at + run, "too many quotes end the raw string");
                }
                self.pos = at + len;
                self.utf8_suffix();
                self.push(INTERP_END, at, 0);
                self.strings.pop();
            }
            Stop::Unclosed => {
                self.error(start, at, "unclosed interpolated string");
                self.strings.pop();
            }
        }
    }

    /// The format specifier of a hole, after its `:`, up to the `}` that closes the hole.
    fn format_specifier(&mut self) {
        let s = self.strings.last_mut().expect("a string is open");
        s.state = State::Hole;
        let (quotes, verbatim) = (s.quotes, s.verbatim);
        let start = self.pos;
        let mut at = start;
        while let Some(&byte) = self.src.get(at) {
            match byte {
                b'}' => break,
                b'\\' if quotes == 0 && !verbatim => at += 2,
                b'"' if quotes == 0 => break,
                b'\n' | b'\r' if quotes == 0 && !verbatim => break,
                _ => at += 1,
            }
        }
        let at = at.min(self.src.len());
        if at > start {
            self.pos = at;
            self.push(INTERP_FORMAT, start, 0);
        }
        self.pos = at;
        if self.src.get(at) != Some(&b'}') {
            self.error(start, at, "unclosed interpolated string");
            self.strings.pop();
        }
    }
}
