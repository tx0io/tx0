//! The lexer, after "Lexical Structure" in the Java Language Specification.
//!
//! Unicode escapes are translated first (see [`escapes`]); the lexer reads the translated
//! text in one pass and reports every piece at its offset in the text as written. Every
//! byte ends up in a token or a trivia piece. Malformed literals keep their extent and get
//! an error, and bytes that start no token become `UNKNOWN` tokens.
//!
//! Beside the tokens, the lexer records what the parser needs to decide between readings
//! without looking far ahead: which tokens follow the previous one without trivia, where
//! each bracket is closed, and where each `<` that may open type arguments is closed.

mod chars;
mod escapes;
mod literals;
mod unicode;

use tx0_syntax::scan::blank_run;
use tx0_syntax::{Lexed, SyntaxKind, TokenSet, TriviaClass, scratch};

use self::chars::{decode, is_java_part, is_java_start};
use self::escapes::Source;
use crate::kind::*;

/// The token follows the previous one without trivia between them.
pub(crate) const JOINED: u8 = 1;
/// The token is the identifier `non`, which can start the modifier `non-sealed`.
pub(crate) const NON: u8 = 2;

/// What the parser needs to know about the tokens beyond what the tree holds. Indices are
/// token indices, EOF included.
#[derive(Debug, Default)]
pub(crate) struct Tokens {
    pub(crate) kinds: Vec<SyntaxKind>,
    pub(crate) flags: Vec<u8>,
    /// For a `(`, `[` or `{`, the index of the bracket that closes it. For a `<`, the index
    /// of the `>` that closes it if everything between them can be part of type
    /// arguments, as in `Map<K, List<V>>`. `u32::MAX` for other tokens and where there is
    /// no closer.
    pub(crate) closers: Vec<u32>,
    /// Whether some bracket is closed by a bracket of another kind or not at all. Valid
    /// programs are always balanced.
    pub(crate) unbalanced: bool,
}

impl Tokens {
    /// Empty tables in buffers the thread kept from the last file.
    fn from_scratch() -> Self {
        Self { kinds: scratch::take(), flags: scratch::take(), closers: scratch::take(), unbalanced: false }
    }

    /// Gives the buffers back to the thread for the next file.
    pub(crate) fn recycle(self) {
        scratch::give(self.kinds);
        scratch::give(self.flags);
        scratch::give(self.closers);
    }
}

/// Lexes `text`.
pub(crate) fn lex(text: &[u8]) -> (Lexed, Tokens) {
    let out = Lexed::new(text);
    let source = Source::new(text);
    let mut lexer = Lexer {
        src: &source.text,
        source: &source,
        pos: 0,
        out,
        tokens: Tokens::from_scratch(),
        brackets: Vec::new(),
        angles: Vec::new(),
        angle_parens: 0,
        trivia_mark: 0,
    };
    let estimate = text.len() / 4 + 16;
    lexer.tokens.kinds.reserve(estimate);
    lexer.tokens.flags.reserve(estimate);
    lexer.tokens.closers.reserve(estimate);
    for &(start, end) in &source.errors {
        lexer.out.error(start, end, "illegal unicode escape");
    }
    lexer.run(text.len());
    (lexer.out, lexer.tokens)
}

struct Lexer<'a> {
    /// The translated text.
    src: &'a [u8],
    source: &'a Source<'a>,
    pos: usize,
    out: Lexed,
    tokens: Tokens,
    /// Indices of the open `(`, `[` and `{`.
    brackets: Vec<u32>,
    /// Indices of the `<` that may open type arguments and are not closed yet.
    angles: Vec<u32>,
    /// While `angles` is not empty: the depth of parentheses of annotation arguments, as
    /// in `List<@Size(max = 3) String>`, inside which tokens are not looked at.
    angle_parens: u32,
    /// Number of trivia pieces when the last token was pushed.
    trivia_mark: usize,
}

impl Lexer<'_> {
    fn run(&mut self, written_len: usize) {
        self.start_of_file();
        loop {
            self.trivia();
            if self.pos >= self.src.len() {
                break;
            }
            let start = self.pos;
            let (kind, flags) = self.token();
            self.push(kind, start, flags);
        }
        self.tokens.unbalanced |= !self.brackets.is_empty();
        let joined = !self.tokens.kinds.is_empty() && self.out.trivia_pieces().len() == self.trivia_mark;
        self.out.finish(written_len);
        self.tokens.kinds.push(SyntaxKind::EOF);
        self.tokens.flags.push(if joined { JOINED } else { 0 });
        self.tokens.closers.push(u32::MAX);
    }

    /// A byte order mark is trivia of the first token.
    fn start_of_file(&mut self) {
        if self.src.starts_with("\u{feff}".as_bytes()) {
            self.pos = 3;
            self.out.trivia(WHITESPACE, TriviaClass::Whitespace, 0);
        }
    }

    fn written(&self, offset: usize) -> usize {
        self.source.written(offset)
    }

    fn push(&mut self, kind: SyntaxKind, start: usize, mut flags: u8) {
        if !self.tokens.kinds.is_empty() && self.out.trivia_pieces().len() == self.trivia_mark {
            flags |= JOINED;
        }
        let written = self.written(start);
        self.out.token(kind, written);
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
        const INSIDE: TokenSet = NAME_TOKENS.union(PRIMITIVE_TYPES).union(TokenSet::new(&[
            UNDERSCORE, QUESTION, EXTENDS_KW, SUPER_KW, DOT, L_BRACK, R_BRACK, COMMA, AT,
        ]));
        if kind == LT {
            self.angles.push(index);
            return;
        }
        if self.angles.is_empty() {
            return;
        }
        if self.angle_parens > 0 {
            match kind {
                L_PAREN => self.angle_parens += 1,
                R_PAREN => self.angle_parens -= 1,
                _ => {}
            }
            return;
        }
        match kind {
            GT => {
                let open = self.angles.pop().expect("an angle is open");
                self.tokens.closers[open as usize] = index;
            }
            L_PAREN if self.after_annotation_name() => self.angle_parens = 1,
            _ if INSIDE.contains(kind) => {}
            _ => self.angles.clear(),
        }
    }

    /// Whether the tokens before the one just pushed are `@` and a qualified name, so that
    /// a `(` starts the arguments of an annotation.
    fn after_annotation_name(&self) -> bool {
        let kinds = &self.tokens.kinds;
        // The token just pushed is the last; the name ends before it.
        let mut at = kinds.len() - 1;
        loop {
            if at == 0 || !NAME_TOKENS.contains(kinds[at - 1]) {
                return false;
            }
            at -= 1;
            match at.checked_sub(1).map(|before| kinds[before]) {
                Some(AT) => return true,
                Some(DOT) => at -= 1,
                _ => return false,
            }
        }
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.src.get(self.pos + ahead).copied().unwrap_or(0)
    }

    /// Reports an error over a range of the translated text.
    fn error(&mut self, start: usize, end: usize, message: &str) {
        let (start, end) = (self.written(start), self.written(end));
        self.out.error(start, end, message);
    }

    fn trivia_piece(&mut self, kind: SyntaxKind, class: TriviaClass, start: usize) {
        let written = self.written(start);
        self.out.trivia(kind, class, written);
    }

    /// Lexes trivia up to the next token.
    fn trivia(&mut self) {
        while let Some(&byte) = self.src.get(self.pos) {
            let start = self.pos;
            match byte {
                b' ' | b'\t' | b'\n' | b'\r' | 0x0c => {
                    loop {
                        self.pos = blank_run(self.src, self.pos);
                        if !matches!(self.src.get(self.pos), Some(b'\n' | b'\r' | 0x0c)) {
                            break;
                        }
                        self.pos += 1;
                    }
                    self.trivia_piece(WHITESPACE, TriviaClass::Whitespace, start);
                }
                b'/' if self.peek(1) == b'/' => {
                    self.pos = chars::line_end(self.src, start);
                    self.trivia_piece(LINE_COMMENT, TriviaClass::Comment, start);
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
                // The control character SUB may end a file, from times when it marked the
                // end of a text.
                0x1a if start + 1 == self.src.len() => {
                    self.pos += 1;
                    self.trivia_piece(WHITESPACE, TriviaClass::Whitespace, start);
                }
                _ => break,
            }
        }
    }

    /// Lexes one significant token, and returns its kind and flags.
    fn token(&mut self) -> (SyntaxKind, u8) {
        let start = self.pos;
        let byte = self.src[start];
        self.pos += 1;
        let next = self.peek(0);
        let (kind, len) = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$' => return self.identifier(start),
            0x80.. => return self.non_ascii(start),
            b'0'..=b'9' => return (self.number(start), 0),
            b'.' if next.is_ascii_digit() => return (self.number(start), 0),
            b'"' => return (self.string(start), 0),
            b'\'' => return (self.char_literal(start), 0),
            b'(' => (L_PAREN, 1),
            b')' => (R_PAREN, 1),
            b'{' => (L_BRACE, 1),
            b'}' => (R_BRACE, 1),
            b'[' => (L_BRACK, 1),
            b']' => (R_BRACK, 1),
            b';' => (SEMICOLON, 1),
            b',' => (COMMA, 1),
            b'@' => (AT, 1),
            b'~' => (TILDE, 1),
            b'?' => (QUESTION, 1),
            b'.' if next == b'.' && self.peek(1) == b'.' => (DOT3, 3),
            b'.' => (DOT, 1),
            b':' if next == b':' => (COLON2, 2),
            b':' => (COLON, 1),
            b'=' if next == b'=' => (EQ2, 2),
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
                self.error(start, start + 1, "illegal character");
                (SyntaxKind::UNKNOWN, 1)
            }
        };
        self.pos = start + len;
        (kind, 0)
    }

    fn identifier(&mut self, start: usize) -> (SyntaxKind, u8) {
        let mut ascii = true;
        loop {
            self.pos = chars::ascii_part_run(self.src, self.pos);
            let Some(&byte) = self.src.get(self.pos) else { break };
            if byte < 0x80 {
                break;
            } else if let Some((c, len)) = decode(self.src, self.pos)
                && is_java_part(c)
            {
                ascii = false;
                self.pos += len;
            } else {
                break;
            }
        }
        let word = &self.src[start..self.pos];
        if !ascii {
            return (IDENT, 0);
        }
        match keyword(word) {
            Some(kind) => (kind, 0),
            None => (IDENT, if word == b"non" { NON } else { 0 }),
        }
    }

    /// A token starting with a byte outside ASCII: an identifier, or an unknown character.
    fn non_ascii(&mut self, start: usize) -> (SyntaxKind, u8) {
        match decode(self.src, start) {
            Some((c, len)) if is_java_start(c) => {
                self.pos = start + len;
                self.identifier(start)
            }
            Some((_, len)) => {
                self.pos = start + len;
                self.error(start, self.pos, "illegal character");
                (SyntaxKind::UNKNOWN, 0)
            }
            None => {
                // Invalid UTF-8, such as an encoded lone surrogate from an escape, up to the
                // next byte that can start a character.
                while self.pos < self.src.len() && self.src[self.pos] & 0xc0 == 0x80 {
                    self.pos += 1;
                }
                self.error(start, self.pos, "invalid UTF-8");
                (SyntaxKind::UNKNOWN, 0)
            }
        }
    }
}
