//! The grammar: recursive descent over significant tokens, with precedence climbing for
//! binary expressions, following the Java Language Specification and accepting the
//! programs the Java compiler's parser accepts.
//!
//! Java has a handful of places where the next tokens do not tell what follows: whether a
//! statement declares a variable (`a.b.C<D>[] x`) or is an expression, whether `(` starts a
//! cast, a lambda or a parenthesized expression, whether `A<B>` starts a method reference
//! or is a comparison, and whether a `case` label is a pattern. The parser decides each by
//! scanning the token kinds ahead without building anything, as the compiler does, and
//! jumps over brackets and type arguments with the closers the lexer matched, so that every
//! scan stops within the construct it looks at and the work stays linear.
//!
//! Recovery: lists stop at closing brackets and at tokens that end the enclosing construct;
//! unexpected tokens go into ERROR nodes. When the lexer found the brackets unbalanced,
//! which valid code never is, a block also ends at a line that starts left of the line
//! that opened it, or at the same indentation after indented lines, unless the line starts
//! with its `}`. So a missing `}` damages one member and not the rest of the file. Nesting
//! deeper than [`MAX_DEPTH`] becomes an ERROR node.

mod decls;
mod exprs;
mod lookahead;
mod stmts;
mod types;

use std::cell::Cell;

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind, TokenSet};

use crate::kind::*;
use crate::lexer::{JOINED, NON, Tokens};

/// Nesting limit for declarations, statements, expressions and types.
const MAX_DEPTH: u32 = 1024;

/// Tokens that start members of classes rather than statements, for recovery.
const MEMBER_START: TokenSet = TokenSet::new(&[
    PUBLIC_KW,
    PROTECTED_KW,
    PRIVATE_KW,
    STATIC_KW,
    ABSTRACT_KW,
    FINAL_KW,
    NATIVE_KW,
    SYNCHRONIZED_KW,
    TRANSIENT_KW,
    VOLATILE_KW,
    STRICTFP_KW,
    CLASS_KW,
    INTERFACE_KW,
    ENUM_KW,
    RECORD_KW,
    AT,
    VOID_KW,
]);

/// Parses a whole file. Returns the number of token kinds the scans ahead looked at.
pub(crate) fn source_file(p: &mut Parser<'_>, text: &[u8], tokens: &Tokens) -> u64 {
    let mut p =
        P { inner: p, text, tokens, scanned: Cell::new(0), no_lambda: false, last_scan: Cell::new(None) };
    decls::source_file(&mut p);
    p.scanned.get()
}

/// The parser with Java's extras, see the module documentation.
pub(crate) struct P<'p, 't> {
    inner: &'p mut Parser<'t>,
    text: &'p [u8],
    tokens: &'p Tokens,
    /// Token kinds looked at by scans ahead, for the tests of linear time.
    scanned: Cell<u64>,
    /// In a `case` label or guard, where `->` ends the label instead of starting a lambda.
    no_lambda: bool,
    /// The last scan over a type, by its start: a statement start and the expression after
    /// it look at the same type.
    last_scan: Cell<Option<(usize, Option<lookahead::TypeScan>)>>,
}

impl<'p> P<'p, '_> {
    /// The text of the current token, as written.
    fn current_text(&self) -> &'p [u8] {
        let range = self.inner.current_range();
        &self.text[range.to_range()]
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

    /// The kind of the token at index `index`, for scans ahead; EOF past the end.
    fn kind_at(&self, index: usize) -> SyntaxKind {
        #[cfg(debug_assertions)]
        self.scanned.set(self.scanned.get() + 1);
        self.tokens.kinds.get(index).copied().unwrap_or(SyntaxKind::EOF)
    }

    /// The token closing the bracket or `<` at `index`, if the lexer found one.
    fn closer(&self, index: usize) -> Option<usize> {
        let closer = self.tokens.closers.get(index).copied().unwrap_or(u32::MAX);
        (closer != u32::MAX).then_some(closer as usize)
    }

    /// Whether the token `n` places ahead follows the one before it without trivia.
    fn joined(&self, n: usize) -> bool {
        self.tokens.flags.get(self.pos() + n).is_some_and(|flags| flags & JOINED != 0)
    }

    /// Whether the token at `index` follows the one before it without trivia.
    fn joined_at(&self, index: usize) -> bool {
        self.tokens.flags.get(index).is_some_and(|flags| flags & JOINED != 0)
    }

    /// Whether the tokens at `index` are `non-sealed`, written without trivia.
    fn non_sealed_at(&self, index: usize) -> bool {
        self.tokens.flags.get(index).is_some_and(|flags| flags & NON != 0)
            && self.kind_at(index + 1) == MINUS
            && self.joined_at(index + 1)
            && self.kind_at(index + 2) == SEALED_KW
            && self.joined_at(index + 2)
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
    /// nesting returns to this level, or the end of the file. Unlike
    /// [`P::skip_balanced`], this does not trust the lexer's matching, which deep and
    /// broken input defeats.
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

    /// Indentation of the current token if it is the first on its line: the number of
    /// spaces and tabs before it. The look back is bounded, so that the cost per call is
    /// constant.
    fn indent_of_current(&self) -> Option<u32> {
        if !self.inner.at_first_on_line() {
            return None;
        }
        Some(self.indent_before(self.inner.current_range().start as usize))
    }

    /// Indentation of the line that contains the byte at `offset`, up to a bound.
    fn indent_before(&self, offset: usize) -> u32 {
        const LIMIT: usize = 256;
        let line = &self.text[offset.saturating_sub(LIMIT)..offset];
        let start = line.iter().rposition(|&b| b == b'\n' || b == b'\r').map_or(0, |at| at + 1);
        let blanks = line[start..].iter().take_while(|&&b| b == b' ' || b == b'\t').count();
        u32::try_from(blanks).unwrap_or(u32::MAX)
    }

    /// Indentation of the line of the current token, for [`P::at_block_end`].
    fn line_indent(&self) -> u32 {
        self.indent_before(self.inner.current_range().start as usize)
    }

    /// For the members of a brace-delimited list: whether the list should end before the
    /// current token, because the brackets of the file are unbalanced and the token starts
    /// a line left of `indent`, the indentation of the line that opened the list, or at
    /// that indentation after indented members. A `}` at the same indentation closes the
    /// list itself. `indented` remembers whether an earlier member was indented.
    fn at_block_end(&mut self, indent: u32, indented: &mut bool) -> bool {
        if !self.tokens.unbalanced {
            return false;
        }
        if self.at_item_start() {
            return true;
        }
        let Some(current) = self.indent_of_current() else { return false };
        if current < indent || current == indent && *indented && self.at_set(MEMBER_START) {
            return true;
        }
        *indented |= current > indent;
        false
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
        if !self.at(close) {
            self.list_until(close, &mut element);
        }
        self.expect(close);
    }

    /// The elements and commas of [`P::comma_list`], without the brackets.
    fn list_until(&mut self, close: SyntaxKind, element: &mut impl FnMut(&mut Self) -> bool) {
        loop {
            let before = self.pos();
            let progressed = element(self) && self.pos() != before;
            if self.eat(COMMA) {
                if self.at(close) {
                    self.error("element expected");
                    break;
                }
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

    /// Whether the current token starts a declaration at the start of a line without
    /// indentation, while the brackets of the file are unbalanced. Such a token ends any
    /// list and any block, where a missing closer is the likely explanation: declarations
    /// nested in others are indented.
    fn at_item_start(&self) -> bool {
        const ITEM_START: TokenSet = TokenSet::new(&[
            CLASS_KW,
            INTERFACE_KW,
            ENUM_KW,
            RECORD_KW,
            AT,
            IMPORT_KW,
            PACKAGE_KW,
            PUBLIC_KW,
            PROTECTED_KW,
            PRIVATE_KW,
            ABSTRACT_KW,
            FINAL_KW,
            STATIC_KW,
            SEALED_KW,
        ]);
        self.tokens.unbalanced && self.at_set(ITEM_START) && self.inner.at_line_start()
    }

    /// Tokens at which a list gives up, because they belong to an enclosing construct:
    /// closers, and keywords that start declarations and statements.
    fn at_list_stop(&self) -> bool {
        const STOP: TokenSet = TokenSet::new(&[
            R_PAREN,
            R_BRACK,
            R_BRACE,
            L_BRACE,
            SEMICOLON,
            CLASS_KW,
            INTERFACE_KW,
            ENUM_KW,
            PUBLIC_KW,
            PRIVATE_KW,
            PROTECTED_KW,
            STATIC_KW,
            ABSTRACT_KW,
            IF_KW,
            FOR_KW,
            WHILE_KW,
            DO_KW,
            RETURN_KW,
            TRY_KW,
            CATCH_KW,
            FINALLY_KW,
            ELSE_KW,
            THROW_KW,
            BREAK_KW,
            CONTINUE_KW,
            CASE_KW,
            IMPORT_KW,
            PACKAGE_KW,
        ]);
        self.at_set(STOP) || self.at_eof() || self.at_item_start()
    }
}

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
