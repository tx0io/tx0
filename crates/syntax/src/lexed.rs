use crate::tree::index_u32;
use crate::{SyntaxError, SyntaxKind, TextRange, Token, Trivia, TriviaClass};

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
    /// If the text is 4 GiB or longer, since trees use 32-bit offsets.
    #[must_use]
    pub fn new(text: &[u8]) -> Self {
        index_u32(text.len());
        // Typical source has a token every five bytes and about as much trivia.
        let estimate = text.len() / 5 + 1;
        Self { tokens: Vec::with_capacity(estimate), trivia: Vec::with_capacity(estimate), ..Self::default() }
    }

    pub fn trivia(&mut self, kind: SyntaxKind, class: TriviaClass, start: usize) {
        self.trivia.push(Trivia { kind, class, start: index_u32(start) });
    }

    pub fn token(&mut self, kind: SyntaxKind, start: usize) {
        self.tokens.push(Token { kind, start: index_u32(start), trivia: self.pending });
        self.pending = index_u32(self.trivia.len());
    }

    /// A token without text, such as an automatic semicolon, at the end of the previous
    /// token. Trivia pushed since then stays pending: it follows the inserted token in the
    /// text and belongs to the next real one.
    pub fn insert(&mut self, kind: SyntaxKind, start: usize) {
        self.tokens.push(Token { kind, start: index_u32(start), trivia: self.pending });
    }

    pub fn error(&mut self, start: usize, end: usize, message: impl Into<String>) {
        let range = TextRange::new(index_u32(start), index_u32(end));
        self.errors.push(SyntaxError { range, message: message.into() });
    }

    /// Ends the token stream with EOF, which takes the trivia at the end of the file.
    pub fn finish(&mut self, text_len: usize) {
        self.token(SyntaxKind::EOF, text_len);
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
