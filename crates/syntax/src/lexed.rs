use crate::scratch;
use crate::tree::index_u32;
use crate::{SyntaxError, SyntaxKind, TextRange, Token, Trivia, TriviaClass};

/// Longest text a tree can hold. Offsets and indices are 32 bits, and a text of `n` bytes
/// has at most `2n + 1` tokens, counting inserted ones and EOF.
pub const MAX_TEXT_LEN: usize = (u32::MAX / 2) as usize;

/// The output of a lexer: significant tokens, trivia and lexical errors.
///
/// A lexer walks the text once and reports every piece in order. Pieces must tile the text:
/// each starts where the previous one ends, which is what makes the tree lossless.
#[derive(Clone, Debug, Default)]
pub struct Lexed {
    pub(crate) tokens: Vec<Token>,
    pub(crate) trivia: Vec<Trivia>,
    pub(crate) errors: Vec<SyntaxError>,
    /// Trivia from this index on belongs to the next token pushed.
    pending: u32,
}

impl Lexed {
    /// # Panics
    ///
    /// If the text is longer than [`MAX_TEXT_LEN`].
    #[must_use]
    pub fn new(text: &[u8]) -> Self {
        assert!(text.len() <= MAX_TEXT_LEN, "syntax trees hold at most {MAX_TEXT_LEN} bytes");
        // Source code has about one token in five bytes and half as many trivia pieces.
        // The buffers come from the thread, usually large enough already, and the tree
        // copies out what it needs.
        let estimate = text.len() / 4 + 16;
        let (mut tokens, mut trivia) = (scratch::take(), scratch::take());
        tokens.reserve(estimate);
        trivia.reserve(estimate / 2);
        Self { tokens, trivia, errors: Vec::new(), pending: 0 }
    }

    #[inline]
    pub fn trivia(&mut self, kind: SyntaxKind, class: TriviaClass, start: usize) {
        self.trivia.push(Trivia { kind, class, start: offset(start) });
    }

    #[inline]
    pub fn token(&mut self, kind: SyntaxKind, start: usize) {
        self.flagged_token(kind, start, 0);
    }

    /// A token with flags for the grammar, see [`Token::flags`].
    #[inline]
    pub fn flagged_token(&mut self, kind: SyntaxKind, start: usize, flags: u8) {
        self.tokens.push(Token { kind, flags, start: offset(start), trivia: self.pending });
        self.pending = offset(self.trivia.len());
    }

    /// A token without text, such as an automatic semicolon, at the end of the previous
    /// token. Trivia pushed since then stays pending: it follows the inserted token in the
    /// text and belongs to the next real one.
    #[inline]
    pub fn insert(&mut self, kind: SyntaxKind, start: usize) {
        self.tokens.push(Token { kind, flags: 0, start: offset(start), trivia: self.pending });
    }

    pub fn error(&mut self, start: usize, end: usize, message: impl Into<String>) {
        let range = TextRange::new(index_u32(start), index_u32(end));
        self.errors.push(SyntaxError { range, message: message.into() });
    }

    /// Ends the token stream with EOF, which takes the trivia at the end of the file.
    pub fn finish(&mut self, text_len: usize) {
        self.token(SyntaxKind::EOF, text_len);
    }

    /// Like [`Lexed::finish`], with flags for the grammar on EOF.
    pub fn finish_flagged(&mut self, text_len: usize, flags: u8) {
        self.flagged_token(SyntaxKind::EOF, text_len, flags);
    }

    #[must_use]
    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }

    #[must_use]
    pub fn trivia_pieces(&self) -> &[Trivia] {
        &self.trivia
    }

    #[must_use]
    pub fn errors(&self) -> &[SyntaxError] {
        &self.errors
    }
}

/// The buffers go back to the thread for the next file.
impl Drop for Lexed {
    fn drop(&mut self) {
        scratch::give(std::mem::take(&mut self.tokens));
        scratch::give(std::mem::take(&mut self.trivia));
    }
}

/// An offset into the text, or a count of trivia, both bounded by the text length, which
/// [`Lexed::new`] checked.
#[allow(clippy::cast_possible_truncation)]
fn offset(value: usize) -> u32 {
    value as u32
}
