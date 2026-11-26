//! The parser side of tree building: a cursor over significant tokens that records events.
//!
//! A grammar never builds nodes directly. It opens a [`Marker`] where a node may start,
//! consumes tokens, and completes the marker with a kind once it knows what it parsed, or
//! abandons it. Decisions that are only possible later are made by rewriting events:
//! [`CompletedMarker::precede`] wraps a finished node in a new parent (left recursion in
//! binary expressions), [`CompletedMarker::dissolve`] removes a node but keeps its
//! contents, and [`CompletedMarker::extend_to`] lets a node absorb the siblings after it.
//! Each rewrite touches a fixed number of events, so they cost nothing in the worst case.

use std::cell::Cell;

use crate::tree::{index_u32, token_range};
use crate::{Language, Lexed, SyntaxError, SyntaxKind, TextRange, Token, TokenSet, Trivia};

/// Marks a `Start` event whose node was abandoned or dissolved.
pub(crate) const TOMBSTONE: SyntaxKind = SyntaxKind::new(u16::MAX);

/// How many times the parser may look at tokens without consuming one. A grammar loop
/// that forgets to advance exhausts this quickly, while honest lookahead, even unwinding
/// from the deepest nesting at the end of a file, stays far below it.
const FUEL: u32 = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// Opens a node. `forward_parent` is the distance to the `Start` of a node created
    /// later by `precede` that wraps this one, or zero.
    Start {
        kind: SyntaxKind,
        forward_parent: u32,
    },
    Finish,
    Token,
    /// A removed `Finish`, or a `Start` that was already processed.
    Nothing,
}

/// A parser over the significant tokens of one file.
#[derive(Debug)]
pub struct Parser<'t> {
    language: &'static Language,
    text: &'t [u8],
    tokens: &'t [Token],
    trivia: &'t [Trivia],
    pos: usize,
    pub(crate) events: Vec<Event>,
    pub(crate) errors: Vec<SyntaxError>,
    depth: u32,
    steps: Cell<u64>,
    fuel: Cell<u32>,
}

impl<'t> Parser<'t> {
    pub(crate) fn new(language: &'static Language, text: &'t [u8], lexed: &'t Lexed) -> Self {
        let tokens = lexed.tokens();
        Self {
            language,
            text,
            tokens,
            trivia: lexed.trivia_pieces(),
            pos: 0,
            events: Vec::with_capacity(tokens.len() * 2),
            errors: Vec::new(),
            depth: 0,
            steps: Cell::new(0),
            fuel: Cell::new(FUEL),
        }
    }

    /// Kind of the token `n` places ahead; EOF past the end.
    #[must_use]
    pub fn nth(&self, n: usize) -> SyntaxKind {
        self.steps.set(self.steps.get() + 1);
        let fuel = self.fuel.get();
        debug_assert!(fuel > 0, "the parser is not making progress");
        self.fuel.set(fuel.saturating_sub(1));
        self.tokens.get(self.pos + n).map_or(SyntaxKind::EOF, |token| token.kind)
    }

    #[must_use]
    pub fn current(&self) -> SyntaxKind {
        self.nth(0)
    }

    #[must_use]
    pub fn at(&self, kind: SyntaxKind) -> bool {
        self.current() == kind
    }

    #[must_use]
    pub fn nth_at(&self, n: usize, kind: SyntaxKind) -> bool {
        self.nth(n) == kind
    }

    #[must_use]
    pub fn at_set(&self, set: TokenSet) -> bool {
        set.contains(self.current())
    }

    #[must_use]
    pub fn at_eof(&self) -> bool {
        self.at(SyntaxKind::EOF)
    }

    /// Whether the current token starts its line, with no indentation before it.
    #[must_use]
    pub fn at_line_start(&self) -> bool {
        match self.tokens.get(self.pos) {
            Some(token) => token.start == 0 || self.text[token.start as usize - 1] == b'\n',
            None => false,
        }
    }

    /// The text of the current token.
    #[must_use]
    pub fn current_text(&self) -> &'t [u8] {
        &self.text[self.current_range().to_range()]
    }

    /// Consumes the current token. At the end of the file this does nothing.
    pub fn bump(&mut self) {
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
            self.fuel.set(FUEL);
            self.events.push(Event::Token);
        }
    }

    /// Consumes the current token if it has the given kind.
    pub fn eat(&mut self, kind: SyntaxKind) -> bool {
        let found = self.at(kind);
        if found {
            self.bump();
        }
        found
    }

    /// Consumes a token of the given kind, or reports it missing.
    pub fn expect(&mut self, kind: SyntaxKind) -> bool {
        let found = self.eat(kind);
        if !found {
            self.error(format!("expected {}", self.language.describe(kind)));
        }
        found
    }

    /// Reports an error at the current token.
    pub fn error(&mut self, message: impl Into<String>) {
        let range = self.current_range();
        self.errors.push(SyntaxError { range, message: message.into() });
    }

    /// Reports an error and wraps the current token in an ERROR node, unless it is in
    /// `recovery` or at the end, where the caller can continue.
    pub fn error_and_bump(&mut self, message: impl Into<String>, recovery: TokenSet) {
        self.error(message);
        if !self.at_set(recovery) && !self.at_eof() {
            let error = self.start();
            self.bump();
            error.complete(self, SyntaxKind::ERROR);
        }
    }

    #[must_use]
    pub fn current_range(&self) -> TextRange {
        token_range(self.tokens, self.trivia, self.pos, self.text)
    }

    /// Index of the current token, for detecting progress.
    #[must_use]
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Enters one level of nesting, or returns false at `limit`. Each successful call must
    /// be paired with [`Parser::leave`].
    pub fn enter(&mut self, limit: u32) -> bool {
        let ok = self.depth < limit;
        if ok {
            self.depth += 1;
        }
        ok
    }

    pub fn leave(&mut self) {
        debug_assert!(self.depth > 0, "leave without enter");
        self.depth -= 1;
    }

    /// Number of token lookups so far. Tests use it to check that parsing is linear.
    #[must_use]
    pub fn steps(&self) -> u64 {
        self.steps.get()
    }

    /// Opens a node at the current position.
    pub fn start(&mut self) -> Marker {
        let pos = index_u32(self.events.len());
        self.events.push(Event::Start { kind: TOMBSTONE, forward_parent: 0 });
        Marker { pos }
    }
}

/// A node that has been opened but not finished.
#[derive(Debug)]
#[must_use]
pub struct Marker {
    pos: u32,
}

impl Marker {
    pub fn complete(self, p: &mut Parser<'_>, kind: SyntaxKind) -> CompletedMarker {
        let Event::Start { kind: slot, .. } = &mut p.events[self.pos as usize] else {
            unreachable!("a marker points at a Start event")
        };
        *slot = kind;
        let finish = index_u32(p.events.len());
        p.events.push(Event::Finish);
        CompletedMarker { start: self.pos, finish, kind }
    }

    /// Gives up the node; its contents stay where they are.
    pub fn abandon(self, _: &mut Parser<'_>) {}
}

/// A finished node, which can still be wrapped, dissolved or extended.
#[derive(Clone, Copy, Debug)]
pub struct CompletedMarker {
    start: u32,
    finish: u32,
    kind: SyntaxKind,
}

impl CompletedMarker {
    #[must_use]
    pub fn kind(self) -> SyntaxKind {
        self.kind
    }

    /// Opens a new node that starts where this one starts and will contain it.
    pub fn precede(self, p: &mut Parser<'_>) -> Marker {
        let parent = p.start();
        let Event::Start { forward_parent, .. } = &mut p.events[self.start as usize] else {
            unreachable!("a completed marker points at a Start event")
        };
        debug_assert_eq!(*forward_parent, 0, "a node can only be preceded once");
        *forward_parent = parent.pos - self.start;
        parent
    }

    /// Removes the node and leaves its children and tokens to its parent.
    pub fn dissolve(self, p: &mut Parser<'_>) {
        self.set_start_kind(p, TOMBSTONE);
        p.events[self.finish as usize] = Event::Nothing;
    }

    /// Makes this node end where `later` ends, so that it contains everything between them
    /// and the contents of `later`, which disappears. `later` must be a later sibling.
    pub fn extend_to(self, p: &mut Parser<'_>, later: Self) {
        debug_assert!(self.finish < later.start, "can only extend to a later sibling");
        p.events[self.finish as usize] = Event::Nothing;
        later.set_start_kind(p, TOMBSTONE);
    }

    fn set_start_kind(self, p: &mut Parser<'_>, new: SyntaxKind) {
        let Event::Start { kind, .. } = &mut p.events[self.start as usize] else {
            unreachable!("a completed marker points at a Start event")
        };
        *kind = new;
    }
}
