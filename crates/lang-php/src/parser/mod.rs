//! The grammar: recursive descent over significant tokens, with precedence climbing for
//! binary expressions, following PHP's own grammar and accepting the programs PHP 8.5
//! accepts.
//!
//! PHP needs little lookahead: a name followed by `:` is a label, `static` followed by a
//! variable declares static variables, `enum` followed by a name declares an enum, and in
//! a parameter `&` followed by a variable passes by reference where otherwise it joins an
//! intersection type. Each is decided by the next one or two tokens.
//!
//! Recovery: lists stop at closing brackets and at tokens that start statements;
//! unexpected tokens go into ERROR nodes. When the lexer found the brackets unbalanced,
//! which valid code never is, a block also ends at a line that starts without indentation
//! with a keyword that starts a declaration, so that a missing `}` damages one function
//! and not the rest of the file. Nesting deeper than [`MAX_DEPTH`] becomes an ERROR node.

mod decls;
mod exprs;
mod stmts;
mod types;

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind, TokenSet};

use crate::kind::*;
use crate::lexer::Tokens;

/// Nesting limit for statements, expressions and types.
const MAX_DEPTH: u32 = 1024;

/// Parses a whole file.
pub(crate) fn source_file(p: &mut Parser<'_>, tokens: &Tokens) {
    let mut p = P { inner: p, unbalanced: tokens.unbalanced };
    stmts::source_file(&mut p);
}

/// The parser with PHP's extras, see the module documentation.
pub(crate) struct P<'p, 't> {
    inner: &'p mut Parser<'t>,
    unbalanced: bool,
}

impl P<'_, '_> {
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

    fn at_eof(&self) -> bool {
        self.at(SyntaxKind::EOF)
    }

    /// Whether the current token is an identifier with the given text, in any case.
    fn at_contextual(&self, word: &str) -> bool {
        self.at(IDENT) && self.inner.current_text().eq_ignore_ascii_case(word.as_bytes())
    }

    fn pos(&self) -> usize {
        self.inner.position()
    }

    fn bump(&mut self) {
        self.inner.bump();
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

    /// Ends a statement: `;`, or a closing tag, which ends it as well.
    fn expect_end(&mut self) {
        if !self.eat(SEMICOLON) && !self.eat(CLOSE_TAG) {
            self.error("expected `;`");
        }
    }

    /// Whether the current token ends a statement.
    fn at_end(&self) -> bool {
        self.at(SEMICOLON) || self.at(CLOSE_TAG)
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
    /// nesting returns to this level, or the end of the file.
    fn skip_nested(&mut self) {
        let mut depth = 0usize;
        loop {
            match self.current() {
                L_PAREN | L_BRACK | L_BRACE | CURLY_OPEN | DOLLAR_BRACE | ATTR_OPEN => depth += 1,
                R_PAREN | R_BRACK | R_BRACE => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump();
            if depth == 0 || self.at_eof() {
                return;
            }
        }
    }

    /// Wraps the current token in an ERROR node, together with everything nested in it if
    /// it opens a bracket.
    fn skip_into_error(&mut self) {
        if self.at_eof() {
            return;
        }
        let m = self.start();
        if self.at_set(TokenSet::new(&[L_PAREN, L_BRACK, L_BRACE, ATTR_OPEN])) {
            self.skip_nested();
        } else {
            self.bump();
        }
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

    /// Whether the current token starts a declaration at the start of a line without
    /// indentation, while the brackets of the file are unbalanced. Such a token ends any
    /// list and any block, where a missing closer is the likely explanation: declarations
    /// nested in others are indented.
    fn at_item_start(&self) -> bool {
        const ITEM_START: TokenSet = TokenSet::new(&[
            FUNCTION_KW,
            CLASS_KW,
            INTERFACE_KW,
            TRAIT_KW,
            ABSTRACT_KW,
            FINAL_KW,
            READONLY_KW,
            NAMESPACE_KW,
            USE_KW,
            ATTR_OPEN,
        ]);
        self.unbalanced && self.at_set(ITEM_START) && self.inner.at_line_start()
    }

    /// Tokens at which a list gives up, because they belong to an enclosing construct:
    /// closers, and keywords that start declarations and statements.
    fn at_list_stop(&self) -> bool {
        const STOP: TokenSet = TokenSet::new(&[
            R_PAREN,
            R_BRACK,
            R_BRACE,
            SEMICOLON,
            CLOSE_TAG,
            INLINE_HTML,
            CLASS_KW,
            IF_KW,
            FOREACH_KW,
            FOR_KW,
            WHILE_KW,
            RETURN_KW,
            ECHO_KW,
            TRY_KW,
            CATCH_KW,
            ELSE_KW,
            ELSEIF_KW,
            ENDIF_KW,
            ENDFOREACH_KW,
            ENDFOR_KW,
            ENDWHILE_KW,
            CASE_KW,
            NAMESPACE_KW,
        ]);
        if self.at_set(NAME_LIKE) && self.nth_at(1, COLON) {
            // A named argument, which may be named like any keyword.
            return false;
        }
        self.at_set(STOP) || self.at_eof() || self.at_item_start()
    }

    /// Like `comma_list`, for a list that cannot be empty: an empty one gets the error
    /// `what`.
    fn nonempty_comma_list(
        &mut self,
        open: SyntaxKind,
        close: SyntaxKind,
        what: &str,
        element: impl FnMut(&mut Self) -> bool,
    ) {
        if self.at(open) && self.nth_at(1, close) {
            self.bump();
            self.error(what);
            self.expect(close);
            return;
        }
        self.comma_list(open, close, element);
    }

    /// Parses elements between `open` and `close`, separated by commas, with an optional
    /// trailing comma. `element` parses one element and returns whether it consumed
    /// anything; tokens it cannot use go into ERROR nodes, and the list ends early at a
    /// token that closes an enclosing construct.
    fn comma_list(
        &mut self,
        open: SyntaxKind,
        close: SyntaxKind,
        mut element: impl FnMut(&mut Self) -> bool,
    ) {
        if !self.expect(open) {
            return;
        }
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
            self.eat(COMMA);
        }
        self.expect(close);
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
