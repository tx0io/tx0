//! The grammar: recursive descent over significant tokens, with precedence climbing for
//! binary expressions, following the Rust reference and accepting what the Rust compiler's
//! parser accepts before macro expansion.
//!
//! Rust needs little lookahead. The places that need some are decided by the next few
//! token kinds: whether `unsafe`, `async`, `const` or `static` starts an item or an
//! expression, whether `pub(` restricts visibility, and whether a parameter is `self`. Two
//! restrictions follow the compiler: in the condition of `if`, `while`, `match` and `for`
//! a path followed by `{` is not a struct expression, and an expression statement that
//! starts with a block, as `if` or `match`, ends after it unless a method call follows.
//!
//! Recovery: lists stop at closing brackets and at tokens that end the enclosing construct;
//! unexpected tokens go into ERROR nodes. When the lexer found the brackets unbalanced,
//! which valid code never is, a block also ends at a line that starts with an item keyword
//! in the first column, so a missing `}` damages one function and not the rest of the file.
//! Nesting deeper than [`MAX_DEPTH`] becomes an ERROR node.

mod attrs;
mod exprs;
mod items;
mod paths;
mod patterns;
mod types;

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind, TokenSet};

use crate::kind::*;
use crate::lexer::{JOINED, Tokens};

/// Nesting limit for items, statements, expressions, patterns, types and token trees.
const MAX_DEPTH: u32 = 1024;

/// Parses a whole file.
pub(crate) fn source_file(p: &mut Parser<'_>, text: &[u8], tokens: &Tokens) {
    let mut p = P { inner: p, text, tokens, no_struct: false };
    items::source_file(&mut p);
}

/// The parser with Rust's extras, see the module documentation.
pub(crate) struct P<'p, 't> {
    inner: &'p mut Parser<'t>,
    text: &'p [u8],
    tokens: &'p Tokens,
    /// In a condition or scrutinee, where `{` after a path opens the body.
    no_struct: bool,
}

impl<'p> P<'p, '_> {
    /// The text of the current token, as written.
    fn current_text(&self) -> &'p [u8] {
        let range = self.inner.current_range();
        &self.text[range.to_range()]
    }

    /// Whether the token `n` places ahead is the identifier `word`, for contextual keywords.
    fn nth_is_word(&self, n: usize, word: &[u8]) -> bool {
        if self.nth(n) != IDENT {
            return false;
        }
        let Some(&start) = self.tokens.starts.get(self.pos() + n) else { return false };
        let rest = &self.text[start as usize..];
        rest.starts_with(word)
            && rest.get(word.len()).is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'_'))
    }

    fn at_word(&self, word: &[u8]) -> bool {
        self.nth_is_word(0, word)
    }

    fn pos(&self) -> usize {
        self.inner.position()
    }

    fn nth(&self, n: usize) -> SyntaxKind {
        self.inner.nth(n)
    }

    fn current(&self) -> SyntaxKind {
        self.nth(0)
    }

    fn at(&self, kind: SyntaxKind) -> bool {
        self.nth(0) == kind
    }

    fn nth_at(&self, n: usize, kind: SyntaxKind) -> bool {
        self.nth(n) == kind
    }

    fn at_set(&self, set: TokenSet) -> bool {
        set.contains(self.nth(0))
    }

    fn nth_at_set(&self, n: usize, set: TokenSet) -> bool {
        set.contains(self.nth(n))
    }

    fn at_eof(&self) -> bool {
        self.at(SyntaxKind::EOF)
    }

    /// The token closing the bracket at `index`, if the lexer found one.
    fn closer(&self, index: usize) -> Option<usize> {
        let closer = self.tokens.closers.get(index).copied().unwrap_or(u32::MAX);
        (closer != u32::MAX).then_some(closer as usize)
    }

    /// Whether the token `n` places ahead follows the one before it without trivia.
    fn joined(&self, n: usize) -> bool {
        self.tokens.flags.get(self.pos() + n).is_some_and(|flags| flags & JOINED != 0)
    }

    /// The kind of the last token consumed.
    fn prev_kind(&self) -> SyntaxKind {
        self.inner.prev(1)
    }

    fn bump(&mut self) {
        self.inner.bump();
    }

    /// Consumes `n` tokens.
    fn bump_n(&mut self, n: usize) {
        for _ in 0..n {
            self.bump();
        }
    }

    fn eat(&mut self, kind: SyntaxKind) -> bool {
        let found = self.at(kind);
        if found {
            self.bump();
        }
        found
    }

    fn expect(&mut self, kind: SyntaxKind) -> bool {
        let found = self.eat(kind);
        if !found && !self.at(SyntaxKind::UNKNOWN) {
            self.inner.expect(kind);
        }
        found
    }

    /// Reports an error at the current token, unless it is an invalid character, which
    /// the lexer reported.
    fn error(&mut self, message: &str) {
        if !self.at(SyntaxKind::UNKNOWN) {
            self.inner.error(message);
        }
    }

    fn start(&mut self) -> Marker {
        Marker(self.inner.start())
    }

    /// Wraps the current token in a node of its own.
    fn bump_node(&mut self, kind: SyntaxKind) -> Done {
        let m = self.start();
        self.bump();
        m.complete(self, kind)
    }

    /// Enters one level of nesting, or reports the nesting as too deep, wraps the current
    /// token, and everything nested in it, in an ERROR node and returns false.
    fn enter(&mut self) -> bool {
        if self.inner.enter(MAX_DEPTH) {
            return true;
        }
        self.error("nesting is too deep");
        if !self.at_eof() {
            let m = self.start();
            self.skip_nested();
            m.complete(self, SyntaxKind::ERROR);
        }
        false
    }

    fn leave(&mut self) {
        self.inner.leave();
    }

    /// Consumes the current token and, if it opens a bracket, everything up to where the
    /// nesting returns to this level, or the end of the file. This does not trust the
    /// lexer's matching, which deep and broken input defeats.
    fn skip_nested(&mut self) {
        let mut depth = 0usize;
        loop {
            match self.current() {
                L_PAREN | L_BRACK | L_BRACE => depth += 1,
                R_PAREN | R_BRACK | R_BRACE => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump();
            if depth == 0 || self.at_eof() {
                return;
            }
        }
    }

    /// Consumes the current token and, if it opens a bracket, everything up to the matching
    /// closer, as the lexer matched them.
    fn skip_balanced(&mut self) {
        let closer = self.closer(self.pos());
        self.bump();
        if let Some(closer) = closer {
            while self.pos() <= closer && !self.at_eof() {
                self.bump();
            }
        }
    }

    /// Wraps the current token in an ERROR node, together with everything up to its
    /// matching closer if it opens a bracket.
    fn skip_into_error(&mut self) {
        if self.at_eof() {
            return;
        }
        let m = self.start();
        self.skip_balanced();
        m.complete(self, SyntaxKind::ERROR);
    }

    /// Reports an error at the current token and, unless it is in `recovery` or ends the
    /// file, consumes it into an ERROR node.
    fn error_and_skip(&mut self, message: &str, recovery: TokenSet) {
        self.error(message);
        if !self.at_set(recovery) {
            self.skip_into_error();
        }
    }

    /// Whether the current token starts an item in the first column while the brackets of
    /// the file are unbalanced. Such a token ends any list and any block, where a missing
    /// closer is the likely explanation: items nested in others are indented.
    fn at_item_start(&self) -> bool {
        self.tokens.unbalanced && self.at_set(ITEM_KEYWORDS) && self.inner.at_line_start()
    }

    /// Tokens at which a list gives up, because they belong to an enclosing construct.
    fn at_list_stop(&self) -> bool {
        const STOP: TokenSet = TokenSet::new(&[
            R_PAREN, R_BRACK, R_BRACE, SEMICOLON, STRUCT_KW, ENUM_KW, TRAIT_KW, MOD_KW, USE_KW,
        ]);
        self.at_set(STOP) || self.at_eof() || self.at_item_start()
    }

    /// Parses elements between `open` and `close`, separated by commas. `element` parses
    /// one element and returns whether it consumed anything; tokens it cannot use go into
    /// ERROR nodes, and the list ends early at a token that closes an enclosing construct.
    fn comma_list(
        &mut self,
        open: SyntaxKind,
        close: SyntaxKind,
        mut element: impl FnMut(&mut Self) -> bool,
    ) {
        if !self.expect(open) {
            return;
        }
        let saved = self.no_struct;
        self.no_struct = false;
        self.list_until(close, &mut element);
        self.no_struct = saved;
        self.expect(close);
    }

    /// The elements and commas of [`P::comma_list`], without the brackets. A trailing comma
    /// is allowed.
    fn list_until(&mut self, close: SyntaxKind, element: &mut impl FnMut(&mut Self) -> bool) {
        loop {
            if self.at(close) || self.at_list_stop() {
                break;
            }
            let before = self.pos();
            let progressed = element(self) && self.pos() != before;
            if self.eat(COMMA) {
                continue;
            }
            if self.at(close) || self.at_list_stop() {
                break;
            }
            if progressed {
                self.error("`,` expected");
            }
            self.error_and_skip("unexpected token", TokenSet::EMPTY);
            if self.at(close) || self.at_list_stop() {
                break;
            }
            self.eat(COMMA);
        }
    }
}

/// Keywords that start items in the first column, for recovery.
const ITEM_KEYWORDS: TokenSet = TokenSet::new(&[
    FN_KW, PUB_KW, STRUCT_KW, ENUM_KW, IMPL_KW, TRAIT_KW, MOD_KW, USE_KW, CONST_KW, STATIC_KW, TYPE_KW,
    EXTERN_KW, UNSAFE_KW, ASYNC_KW, POUND,
]);

/// A node that has been opened but not finished.
#[must_use]
pub(crate) struct Marker(tx0_syntax::Marker);

impl Marker {
    fn complete(self, p: &mut P<'_, '_>, kind: SyntaxKind) -> Done {
        Done { inner: self.0.complete(p.inner, kind) }
    }

    fn abandon(self, p: &mut P<'_, '_>) {
        self.0.abandon(p.inner);
    }
}

/// A finished node, which can still be wrapped in a new parent.
#[derive(Clone, Copy)]
pub(crate) struct Done {
    inner: CompletedMarker,
}

impl Done {
    fn kind(self) -> SyntaxKind {
        self.inner.kind()
    }

    fn precede(self, p: &mut P<'_, '_>) -> Marker {
        Marker(self.inner.precede(p.inner))
    }
}
