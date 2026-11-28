//! The grammar: recursive descent over significant tokens, with precedence climbing for
//! binary expressions, following the Kotlin specification.
//!
//! Kotlin separates statements by line breaks as well as by `;`, so the parser looks at
//! where lines break: a line break before `(`, `[`, `{`, `++`, `--`, `!!`, `::` and most
//! binary operators ends the expression before it, while one before `.`, `?.`, `?:`, `&&`,
//! `||` and `as` does not, and a statement ends at a line break whenever it is complete.
//!
//! A few places need a look ahead: whether `<` after a name opens type arguments, as in
//! `listOf<Int>()`, or compares; whether a lambda starts with parameters; whether the
//! tokens after `fun` or `val` name a receiver type; and whether modifiers and annotations
//! at the start of a statement belong to a declaration. The parser decides each by scanning
//! the token kinds ahead without building anything, and jumps over brackets and type
//! arguments with the closers the lexer matched, so that every scan stops within the
//! construct it looks at and the work stays linear.
//!
//! Recovery: lists stop at closing brackets and at tokens that end the enclosing construct;
//! unexpected tokens go into ERROR nodes. When the lexer found the brackets unbalanced,
//! which valid code never is, a block also ends at a line that starts left of the line
//! that opened it, or at the same indentation after indented lines, unless the line starts
//! with its `}`. So a missing `}` damages one declaration and not the rest of the file.
//! Nesting deeper than [`MAX_DEPTH`] becomes an ERROR node.

mod decls;
mod exprs;
mod stmts;
mod types;

use std::cell::Cell;

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind, TokenSet};

use crate::kind::*;
use crate::lexer::{JOINED, NEWLINE, Tokens};

/// Nesting limit for declarations, statements, expressions and types.
const MAX_DEPTH: u32 = 1024;

/// Keywords that start declarations, after any modifiers.
const DECL_KEYWORDS: TokenSet = TokenSet::new(&[
    VAL_KW,
    VAR_KW,
    FUN_KW,
    CLASS_KW,
    INTERFACE_KW,
    OBJECT_KW,
    TYPEALIAS_KW,
    CONSTRUCTOR_KW,
    INIT_KW,
]);

/// Tokens that start members rather than statements, for recovery.
const MEMBER_START: TokenSet = MODIFIER_KEYWORDS.union(DECL_KEYWORDS).union(TokenSet::new(&[AT]));

/// Parses a whole file. Returns the number of token kinds the scans ahead looked at.
pub(crate) fn source_file(p: &mut Parser<'_>, text: &[u8], tokens: &Tokens) -> u64 {
    let mut p =
        P { inner: p, text, tokens, scanned: Cell::new(0), no_lambda: false, type_end: None, newlines: true };
    decls::source_file(&mut p);
    p.scanned.get()
}

/// The parser with Kotlin's extras, see the module documentation.
pub(crate) struct P<'p, 't> {
    inner: &'p mut Parser<'t>,
    text: &'p [u8],
    tokens: &'p Tokens,
    /// Token kinds looked at by scans ahead, for the tests of linear time.
    scanned: Cell<u64>,
    /// Where a `{` after an expression does not pass a lambda to it, as after `by` in a
    /// list of supertypes, where it opens the class body.
    no_lambda: bool,
    /// The index of a `.` at which a type ends, for receiver types: in `fun A.B.f()` the
    /// type is `A.B`.
    type_end: Option<usize>,
    /// Whether line breaks matter. Inside parentheses and brackets they do not, as in the
    /// compiler's parser; braces nested in them make them matter again.
    newlines: bool,
}

impl P<'_, '_> {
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

    fn at_name(&self) -> bool {
        self.at_set(NAME_TOKENS)
    }

    /// The kind of the token at index `index`, for scans ahead; EOF past the end.
    fn kind_at(&self, index: usize) -> SyntaxKind {
        self.scanned.set(self.scanned.get() + 1);
        self.tokens.kinds.get(index).copied().unwrap_or(SyntaxKind::EOF)
    }

    /// The token closing the bracket or `<` at `index`, if the lexer found one.
    fn closer(&self, index: usize) -> Option<usize> {
        let closer = self.tokens.closers.get(index).copied().unwrap_or(u32::MAX);
        (closer != u32::MAX).then_some(closer as usize)
    }

    fn flags_at(&self, index: usize) -> u8 {
        self.tokens.flags.get(index).copied().unwrap_or(0)
    }

    /// Whether a line break comes before the token `n` places ahead.
    fn newline_before(&self, n: usize) -> bool {
        self.newline_at(self.pos() + n)
    }

    /// Whether a line break comes before the token at `index`.
    fn newline_at(&self, index: usize) -> bool {
        self.newlines && self.flags_at(index) & NEWLINE != 0
    }

    /// Runs `f` with line breaks mattering or not, and restores the state after.
    fn with_newlines<T>(&mut self, newlines: bool, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = std::mem::replace(&mut self.newlines, newlines);
        let result = f(self);
        self.newlines = saved;
        result
    }

    /// Whether the token `n` places ahead follows the one before it without trivia.
    fn joined(&self, n: usize) -> bool {
        self.flags_at(self.pos() + n) & JOINED != 0
    }

    /// Whether the token at `index` follows the one before it without trivia.
    fn joined_at(&self, index: usize) -> bool {
        self.flags_at(index) & JOINED != 0
    }

    /// Whether the current token can end a statement here: a line break, `;` or a closer
    /// follows, or the end of the file.
    fn at_statement_end(&self) -> bool {
        self.at_set(TokenSet::new(&[SEMICOLON, R_BRACE, R_PAREN, R_BRACK, TEMPLATE_END]))
            || self.at_eof()
            || self.newline_before(0)
    }

    fn bump(&mut self) {
        self.inner.bump();
    }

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

    /// A declared name: an identifier or a keyword that can be a name.
    fn name(&mut self) -> bool {
        if self.at_name() {
            self.bump_node(NAME);
            true
        } else {
            self.error("name expected");
            false
        }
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
                L_PAREN | L_BRACK | L_BRACE | TEMPLATE_START => depth += 1,
                R_PAREN | R_BRACK | R_BRACE | TEMPLATE_END => depth = depth.saturating_sub(1),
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

    /// Indentation of the current token if it is the first on its line.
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
    /// that indentation after indented members. `indented` remembers whether an earlier
    /// member was indented.
    fn at_block_end(&mut self, indent: u32, indented: &mut bool) -> bool {
        if !self.tokens.unbalanced || self.at(R_BRACE) {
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

    /// Whether the current token starts a declaration at the start of a line without
    /// indentation, while the brackets of the file are unbalanced.
    fn at_item_start(&self) -> bool {
        const ITEM_START: TokenSet = TokenSet::new(&[
            CLASS_KW,
            INTERFACE_KW,
            OBJECT_KW,
            FUN_KW,
            VAL_KW,
            VAR_KW,
            TYPEALIAS_KW,
            IMPORT_KW,
            PACKAGE_KW,
            PUBLIC_KW,
            PROTECTED_KW,
            PRIVATE_KW,
            INTERNAL_KW,
            ABSTRACT_KW,
            OPEN_KW,
            DATA_KW,
            SEALED_KW,
            ENUM_KW,
            AT,
        ]);
        self.tokens.unbalanced && self.at_set(ITEM_START) && self.inner.at_line_start()
    }

    /// Parses elements between `open` and `close`, separated by commas, with an optional
    /// comma after the last. `element` parses one element and returns whether it consumed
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

    /// Tokens at which a list gives up, because they belong to an enclosing construct.
    fn at_list_stop(&self) -> bool {
        const STOP: TokenSet = TokenSet::new(&[
            R_PAREN,
            R_BRACK,
            R_BRACE,
            TEMPLATE_END,
            SEMICOLON,
            CLASS_KW,
            INTERFACE_KW,
            PACKAGE_KW,
            IMPORT_KW,
            FOR_KW,
            WHILE_KW,
            DO_KW,
        ]);
        self.at_set(STOP) || self.at_eof() || self.at_item_start()
    }

    /// Whether the modifier keyword at `index` is used as a modifier: it is followed on the
    /// same line by another modifier, an annotation, a declaration keyword or a name, as in
    /// `data class`, `private set` or `vararg items`. Otherwise it is a name, as in
    /// `value = 1`, or `value` ending a branch before a declaration on the next line.
    fn modifier_at(&self, index: usize) -> bool {
        if !MODIFIER_KEYWORDS.contains(self.kind_at(index)) || self.newline_at(index + 1) {
            return false;
        }
        let next = self.kind_at(index + 1);
        NAME_TOKENS.contains(next) || DECL_KEYWORDS.contains(next) || next == AT && !self.joined_at(index + 1)
    }

    /// The index after the annotation that starts at `index` with `@`, for scans ahead.
    fn skip_annotation(&self, index: usize) -> usize {
        let mut i = index + 1;
        if NAME_TOKENS.contains(self.kind_at(i)) && self.kind_at(i + 1) == COLON && self.joined_at(i + 1) {
            i += 2;
        }
        if self.kind_at(i) == L_BRACK {
            return self.closer(i).map_or(i + 1, |c| c + 1);
        }
        while NAME_TOKENS.contains(self.kind_at(i)) {
            i += 1;
            if self.kind_at(i) == LT
                && let Some(c) = self.closer(i)
            {
                i = c + 1;
            }
            if self.kind_at(i) == DOT && NAME_TOKENS.contains(self.kind_at(i + 1)) {
                i += 1;
            } else {
                break;
            }
        }
        if self.kind_at(i) == L_PAREN && !self.newline_at(i) {
            return self.closer(i).map_or(i + 1, |c| c + 1);
        }
        i
    }

    /// The index after the modifiers and annotations that start at `index`.
    fn skip_modifiers(&self, mut index: usize) -> usize {
        loop {
            match self.kind_at(index) {
                AT => index = self.skip_annotation(index),
                CONTEXT_KW if self.kind_at(index + 1) == L_PAREN => match self.closer(index + 1) {
                    Some(c) => index = c + 1,
                    None => return index,
                },
                _ if self.modifier_at(index) => index += 1,
                _ => return index,
            }
        }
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
    fn precede(self, p: &mut P<'_, '_>) -> Marker {
        Marker(self.inner.precede(p.inner))
    }
}
