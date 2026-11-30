//! The grammar: recursive descent over significant tokens, with precedence climbing for
//! binary expressions, following the structure of the TypeScript compiler's parser so that
//! both accept the same programs.
//!
//! The grammar runs on [`P`], a thin layer over the shared [`Parser`] that adds what
//! JavaScript needs beyond it:
//!
//! - **Token flags** from the lexer: line breaks, for automatic semicolon insertion and
//!   the many rules of the form "no line break here", and adjacency, for composing `>>`.
//! - **Speculation.** Some decisions need a look at a whole type first: whether `f<T>(x)`
//!   is a call with type arguments or two comparisons, and whether `(a): T => b` is an
//!   arrow function. [`P::speculate_at`] runs the type grammar over the tokens without
//!   building anything and reports where it ended. Types contain no constructs that
//!   speculate again, and results are remembered per token, so the work stays linear.
//! - **Relexing.** At a `/` or `<` that the lexer read differently from what the grammar
//!   expects, the parser records the token's correct reading and stops; the file is then
//!   lexed again with that reading and parsed from the start. Each round settles the first
//!   disagreement for good, and the number of rounds is bounded.
//!
//! Recovery: lists stop at closing brackets and at tokens that end the enclosing
//! construct; statements end at a line break when they cannot continue; unexpected tokens
//! go into ERROR nodes. When the lexer found the brackets unbalanced, which valid code
//! never is, a statement at the start of a line without indentation also closes the blocks
//! opened since an indented line, and a declaration such as `function` there closes them in
//! any case, so a missing `}` damages one declaration and not the rest of the file.
//! Nesting deeper than [`MAX_DEPTH`] becomes an ERROR node.

mod classes;
mod decls;
mod exprs;
mod jsx;
mod lookahead;
mod stmts;
mod types;

use std::collections::HashMap;

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind, Token, TokenSet};

use crate::Dialect;
use crate::kind::*;
use crate::lexer::{JOINED, JSX_START, NEWLINE_BEFORE, Reading, Relex, Tokens};

/// Nesting limit for statements, expressions, types and JSX elements.
const MAX_DEPTH: u32 = 1024;

/// How many times speculation may look at tokens without consuming one, checked in debug
/// builds as the shared parser checks itself.
#[cfg(debug_assertions)]
const SPEC_FUEL: u32 = 1 << 20;

/// How many times a file may be lexed again because the parser read a `/` or `<`
/// differently from the lexer. Valid code rarely needs more than one round.
const MAX_RELEX: usize = 8;

/// The same, once the parser has reported an error: in broken code, relexing rarely helps
/// and each round costs a parse.
const MAX_RELEX_AFTER_ERRORS: usize = 2;

/// Parses a whole file, after `rounds` rounds of relexing. Returns the correction the lexer
/// needs if the grammar stopped at a token it read differently, and the token lookups made
/// in speculation. Without rounds left, such tokens are errors.
pub(crate) fn source_file(
    p: &mut Parser<'_>,
    tokens: &Tokens,
    dialect: Dialect,
    rounds: usize,
) -> (Option<Relex>, u64) {
    let mut p = P::new(p, tokens, dialect);
    p.rounds = rounds;
    // In a module, `await` at the top level is an operator, except in declaration files.
    p.context = p.context.with(Context::AWAIT, tokens.module && !dialect.declaration);
    stmts::source_file(&mut p);
    (p.relex, p.spec_steps)
}

/// Grammar context that changes how tokens are read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Context(u8);

impl Context {
    /// In the head of a `for` statement, where `in` ends the expression.
    const NO_IN: Self = Self(1);
    /// Inside a generator, where `yield` is an operator.
    const YIELD: Self = Self(2);
    /// Inside an async function, where `await` is an operator.
    const AWAIT: Self = Self(4);
    /// Inside a decorator, where `[` does not continue the expression.
    const DECORATOR: Self = Self(8);
    /// In the constraint of `infer X extends C` and in the `extends` part of a
    /// conditional type, where `extends` does not start another conditional type.
    const NO_CONDITIONAL: Self = Self(16);
    /// In the return type of an arrow function in a Flow file, where `=>` is the arrow's,
    /// not that of a function type `T => U`.
    const NO_BARE_ARROW: Self = Self(32);

    fn has(self, flag: Self) -> bool {
        self.0 & flag.0 != 0
    }

    fn with(self, flag: Self, on: bool) -> Self {
        if on { Self(self.0 | flag.0) } else { Self(self.0 & !flag.0) }
    }
}

/// The parser with JavaScript's extras, see the module documentation.
pub(crate) struct P<'p, 't> {
    inner: &'p mut Parser<'t>,
    /// The tokens of the inner parser, for lookups at any index.
    stream: &'t [Token],
    tokens: &'p Tokens,
    dialect: Dialect,
    context: Context,
    /// While speculating, the position in the token stream; the inner parser stays where
    /// it was.
    spec: Option<usize>,
    /// Neither speculating nor stopped for relexing, which is where most lookups are: then
    /// a lookup reads the kind of a token and nothing else.
    plain: bool,
    /// Whether the current speculation met an error, see [`P::speculate_at`].
    spec_failed: bool,
    spec_steps: u64,
    /// Lookups left before speculation must have consumed a token, as in [`Parser::nth`].
    #[cfg(debug_assertions)]
    spec_fuel: u32,
    /// For type arguments parsed in speculation, keyed by the index of their `<` (see
    /// [`lookahead::memo_key`]): where they ended and whether they were closed.
    type_args: HashMap<u32, (u32, bool)>,
    /// Rounds of relexing so far, and whether this round has reported an error.
    rounds: usize,
    reported: bool,
    relex: Option<Relex>,
}

impl<'p, 't> P<'p, 't> {
    fn new(inner: &'p mut Parser<'t>, tokens: &'p Tokens, dialect: Dialect) -> Self {
        Self {
            stream: inner.tokens(),
            inner,
            tokens,
            dialect,
            context: Context::default(),
            spec: None,
            plain: true,
            spec_failed: false,
            spec_steps: 0,
            #[cfg(debug_assertions)]
            spec_fuel: SPEC_FUEL,
            type_args: HashMap::new(),
            rounds: 0,
            reported: false,
            relex: None,
        }
    }

    fn pos(&self) -> usize {
        self.spec.unwrap_or_else(|| self.inner.position())
    }

    fn nth(&mut self, n: usize) -> SyntaxKind {
        if self.plain {
            // The shared parser counts lookups where tests run, with debug assertions.
            #[cfg(debug_assertions)]
            return self.inner.nth(n);
            #[cfg(not(debug_assertions))]
            return self.stream.get(self.inner.position() + n).map_or(SyntaxKind::EOF, |token| token.kind);
        }
        // Outside speculation, which is where most lookups are, `spec_failed` is always
        // false: it is only set while speculating and restored afterwards.
        match self.spec {
            None if self.relex.is_none() => self.inner.nth(n),
            None => SyntaxKind::EOF,
            Some(_) if self.relex.is_some() || self.spec_failed => SyntaxKind::EOF,
            Some(pos) => {
                #[cfg(debug_assertions)]
                {
                    self.spec_steps += 1;
                }
                #[cfg(debug_assertions)]
                {
                    assert!(self.spec_fuel > 0, "speculation is not making progress");
                    self.spec_fuel -= 1;
                }
                self.stream.get(pos + n).map_or(SyntaxKind::EOF, |token| token.kind)
            }
        }
    }

    fn current(&mut self) -> SyntaxKind {
        self.nth(0)
    }

    fn at(&mut self, kind: SyntaxKind) -> bool {
        self.nth(0) == kind
    }

    fn nth_at(&mut self, n: usize, kind: SyntaxKind) -> bool {
        self.nth(n) == kind
    }

    fn at_set(&mut self, set: TokenSet) -> bool {
        set.contains(self.nth(0))
    }

    fn nth_at_set(&mut self, n: usize, set: TokenSet) -> bool {
        set.contains(self.nth(n))
    }

    fn at_eof(&mut self) -> bool {
        self.at(SyntaxKind::EOF)
    }

    fn flags(&self, n: usize) -> u8 {
        self.stream.get(self.pos() + n).map_or(0, |token| token.flags)
    }

    /// Whether a line break comes before the token `n` places ahead.
    fn newline_before(&self, n: usize) -> bool {
        self.flags(n) & NEWLINE_BEFORE != 0
    }

    /// Whether the token `n` places ahead follows the one before it without trivia.
    fn joined(&self, n: usize) -> bool {
        self.flags(n) & JOINED != 0
    }

    fn bump(&mut self) {
        match &mut self.spec {
            Some(pos) => {
                *pos = (*pos + 1).min(self.stream.len() - 1);
                #[cfg(debug_assertions)]
                {
                    self.spec_fuel = SPEC_FUEL;
                }
            }
            None => self.inner.bump(),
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
        if !found && self.reports_errors() {
            self.inner.expect(kind);
            self.reported = true;
        }
        found
    }

    fn error(&mut self, message: &str) {
        if self.reports_errors() {
            self.inner.error(message);
            self.reported = true;
        }
    }

    /// Whether an error at the current token is worth reporting: not after the parse
    /// stopped for relexing, and not at an invalid character, which the lexer reported.
    /// While speculating, an error is not reported but ends the speculation.
    fn reports_errors(&mut self) -> bool {
        if self.spec.is_some() {
            self.spec_failed = true;
            return false;
        }
        self.relex.is_none() && !self.at(SyntaxKind::UNKNOWN)
    }

    /// Text of the current token. Only outside speculation, where nothing needs it.
    fn current_text(&self) -> &'t [u8] {
        debug_assert!(self.spec.is_none(), "token text is not available while speculating");
        self.inner.current_text()
    }

    /// Text of the token `n` ahead; empty while speculating, where no text is available.
    fn nth_text(&self, n: usize) -> &'t [u8] {
        if self.spec.is_some() { b"" } else { self.inner.nth_text(n) }
    }

    fn start(&mut self) -> Marker {
        Marker(if self.spec.is_none() { Some(self.inner.start()) } else { None })
    }

    /// Wraps the current token in a node of its own.
    fn bump_node(&mut self, kind: SyntaxKind) -> Done {
        let m = self.start();
        self.bump();
        m.complete(self, kind)
    }

    /// Runs `f` without building anything, from the token at index `start`, and returns
    /// its result together with the index where it stopped, or `None` there if it met an
    /// error. An error ends the speculation: the tokens after it read as the end of the
    /// file, so that recovery does not carry the speculation past what it was meant to
    /// look at.
    fn speculate_at<T>(&mut self, start: usize, f: impl FnOnce(&mut Self) -> T) -> (T, Option<usize>) {
        let saved = (self.spec, self.spec_failed);
        self.spec = Some(start);
        self.spec_failed = false;
        self.plain = false;
        let result = f(self);
        let end = (!self.spec_failed).then(|| self.pos());
        (self.spec, self.spec_failed) = saved;
        self.plain = self.spec.is_none() && self.relex.is_none();
        (result, end)
    }

    /// Records that the current token, a `/` or `<`, needs `reading`, and stops the parse.
    /// After the last round of relexing, the token is an error instead. While speculating,
    /// the code may not be what the speculation assumes, so corrections are left alone and
    /// end the speculation.
    fn relex(&mut self, reading: Reading) {
        let limit = if self.reported { MAX_RELEX_AFTER_ERRORS } else { MAX_RELEX };
        if self.spec.is_some() || self.rounds >= limit {
            self.error("unexpected token");
        } else if self.relex.is_none() {
            let offset = self.inner.current_range().start;
            self.relex = Some(Relex { offset, reading });
            self.plain = false;
        }
    }

    /// Whether the current `<` was lexed as the start of a JSX element.
    fn at_jsx_start(&mut self) -> bool {
        self.at(LT) && self.flags(0) & JSX_START != 0
    }

    fn with_context<T>(&mut self, context: Context, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = self.context;
        self.context = context;
        let result = f(self);
        self.context = saved;
        result
    }

    fn has(&self, flag: Context) -> bool {
        self.context.has(flag)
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

    /// Consumes the current token and, if it opens a bracket or template substitution,
    /// everything up to where the nesting returns to this level, or the end of the file.
    /// Unlike [`P::skip_balanced`], this does not trust the lexer's matching, which deep and
    /// broken input defeats.
    fn skip_nested(&mut self) {
        let mut depth = 0usize;
        loop {
            match self.current() {
                L_PAREN | L_BRACK | L_BRACE | TEMPLATE_HEAD => depth += 1,
                R_PAREN | R_BRACK | R_BRACE | TEMPLATE_TAIL => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump();
            if depth == 0 || self.at_eof() {
                return;
            }
        }
    }

    fn leave(&mut self) {
        self.inner.leave();
    }

    /// Whether an identifier can be read here: an `IDENT` or a contextual keyword, except
    /// `yield` and `await` where they are operators.
    fn at_identifier(&mut self) -> bool {
        self.nth_is_identifier(0)
    }

    fn nth_is_identifier(&mut self, n: usize) -> bool {
        let kind = self.nth(n);
        match kind {
            IDENT => true,
            YIELD_KW => !self.has(Context::YIELD),
            AWAIT_KW => !self.has(Context::AWAIT),
            _ => CONTEXTUAL_KEYWORDS.contains(kind),
        }
    }

    /// Any identifier or keyword, as allowed after `.` and as a property name.
    fn at_identifier_or_keyword(&mut self) -> bool {
        self.at_set(NAME_TOKENS.union(RESERVED_WORDS))
    }

    /// Consumes a token as a declared name, wrapped in a `NAME` node.
    fn name(&mut self) -> bool {
        if self.at_identifier() {
            self.bump_node(NAME);
            true
        } else {
            self.error_identifier();
            false
        }
    }

    fn error_identifier(&mut self) {
        if self.at_set(RESERVED_WORDS) {
            self.error("identifier expected; this is a reserved word");
        } else {
            self.error("identifier expected");
        }
    }

    /// Ends a statement: a `;`, or, by automatic semicolon insertion, a `}`, the end of the
    /// file or a line break before the next token.
    fn semicolon(&mut self) {
        if !self.eat(SEMICOLON) && !self.can_insert_semicolon() {
            self.error("`;` expected");
        }
    }

    fn can_insert_semicolon(&mut self) -> bool {
        self.at(R_BRACE) || self.at_eof() || self.newline_before(0)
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

    /// Consumes the current token and, if it opens a bracket, everything up to the matching
    /// closer, as the lexer matched them.
    fn skip_balanced(&mut self) {
        let index = self.pos();
        let closer = self.tokens.closers.get(index).copied().unwrap_or(u32::MAX);
        self.bump();
        if closer != u32::MAX {
            while self.pos() <= closer as usize && !self.at_eof() {
                self.bump();
            }
        }
    }

    /// Reports an error at the current token and, unless it is in `recovery` or ends the
    /// file, consumes it into an ERROR node. Invalid characters were reported by the lexer.
    fn error_and_skip(&mut self, message: &str, recovery: TokenSet) {
        if !self.at(SyntaxKind::UNKNOWN) {
            self.error(message);
        }
        if !self.at_set(recovery) {
            self.skip_into_error();
        }
    }

    /// Whether the current token starts a declaration on a line of its own without
    /// indentation, while the brackets of the file are unbalanced. Such a token ends any
    /// list in brackets and any block, where a missing closer is the likely explanation.
    /// Declarations that are common inside functions, such as `const`, end a block only
    /// after indented statements, see [`P::at_outdented_item`].
    fn at_item_start(&mut self) -> bool {
        const ITEM_START: TokenSet = TokenSet::new(&[
            FUNCTION_KW,
            ASYNC_KW,
            CLASS_KW,
            EXPORT_KW,
            IMPORT_KW,
            INTERFACE_KW,
            ENUM_KW,
            NAMESPACE_KW,
            DECLARE_KW,
            ABSTRACT_KW,
            TYPE_KW,
            AT,
        ]);
        self.tokens.unbalanced && self.at_set(ITEM_START) && self.inner.at_line_start() && self.spec.is_none()
    }

    /// For the members of a brace-delimited list, such as the statements of a block:
    /// whether the current token starts a statement on a line without indentation after
    /// indented members, while the brackets of the file are unbalanced. Then a missing `}`
    /// is the likely explanation, and the token belongs to an enclosing list. `indented`
    /// remembers whether an earlier member was indented.
    fn at_outdented_item(&mut self, indented: &mut bool) -> bool {
        if !self.tokens.unbalanced || self.spec.is_some() {
            return false;
        }
        if self.inner.at_line_start() {
            return self.at_item_start() || *indented && !self.at(R_BRACE) && stmts::at_statement_start(self);
        }
        *indented |= self.inner.at_first_on_line();
        false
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
        self.list_until(close, &mut element);
        self.expect(close);
    }

    /// The elements and commas of [`P::comma_list`], without the brackets.
    fn list_until(&mut self, close: SyntaxKind, element: &mut impl FnMut(&mut Self) -> bool) {
        while !self.at(close) && !self.at_eof() && !self.at_item_start() {
            let before = self.pos();
            let progressed = element(self) && self.pos() != before;
            if !progressed && self.at(COMMA) {
                self.error("element expected before `,`");
            }
            if self.eat(COMMA) {
                continue;
            }
            if self.at(close) || self.at_list_stop() {
                break;
            }
            if progressed {
                self.error("`,` expected");
            }
            if !self.at(close) {
                self.error_and_skip("unexpected token", TokenSet::EMPTY);
            }
            self.eat(COMMA);
        }
    }

    /// Tokens at which a list gives up, because they belong to an enclosing construct.
    fn at_list_stop(&mut self) -> bool {
        const STOP: TokenSet = TokenSet::new(&[R_PAREN, R_BRACK, R_BRACE, SEMICOLON]);
        const STATEMENT: TokenSet = TokenSet::new(&[
            VAR_KW,
            LET_KW,
            CONST_KW,
            FUNCTION_KW,
            CLASS_KW,
            IF_KW,
            FOR_KW,
            WHILE_KW,
            DO_KW,
            RETURN_KW,
            SWITCH_KW,
            TRY_KW,
            THROW_KW,
            IMPORT_KW,
            EXPORT_KW,
        ]);
        self.at_set(STOP) || self.at_eof() || self.at_set(STATEMENT) && self.newline_before(0)
    }
}

/// A node that has been opened but not finished. While speculating, it builds nothing.
#[must_use]
pub(crate) struct Marker(Option<tx0_syntax::Marker>);

impl Marker {
    fn complete(self, p: &mut P<'_, '_>, kind: SyntaxKind) -> Done {
        Done { inner: self.0.map(|m| m.complete(p.inner, kind)), kind }
    }

    fn abandon(self, p: &mut P<'_, '_>) {
        if let Some(m) = self.0 {
            m.abandon(p.inner);
        }
    }
}

/// A finished node, which can still be wrapped in a new parent.
#[derive(Clone, Copy)]
pub(crate) struct Done {
    inner: Option<CompletedMarker>,
    kind: SyntaxKind,
}

impl Done {
    fn kind(self) -> SyntaxKind {
        self.kind
    }

    fn precede(self, p: &mut P<'_, '_>) -> Marker {
        Marker(self.inner.map(|m| m.precede(p.inner)))
    }

    /// Removes the node and leaves its contents to its parent.
    fn dissolve(self, p: &mut P<'_, '_>) {
        if let Some(m) = self.inner {
            m.dissolve(p.inner);
        }
    }
}
