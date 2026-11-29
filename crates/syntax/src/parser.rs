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

use crate::scratch;
use crate::tree::token_range;
use crate::{Language, Lexed, SyntaxError, SyntaxKind, TextRange, Token, TokenSet, Trivia};

/// Marks a `Start` event whose node was abandoned or dissolved.
pub(crate) const TOMBSTONE: SyntaxKind = SyntaxKind::new(u16::MAX);

/// How many times the parser may look at tokens without consuming one, checked in debug
/// builds. A grammar loop that forgets to advance exhausts this quickly, while honest
/// lookahead, even unwinding from the deepest nesting at the end of a file, stays far
/// below it.
#[cfg(debug_assertions)]
const FUEL: u32 = 1 << 20;

/// Tokens are not recorded one by one: each event records the index of the next token,
/// which tells the builder where a node starts and ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// Opens a node. `forward_parent` is the distance to the `Start` of a node created
    /// later by `precede` that wraps this one, or zero.
    Start {
        kind: SyntaxKind,
        forward_parent: u32,
        token: u32,
    },
    Finish {
        token: u32,
    },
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
    #[cfg(debug_assertions)]
    fuel: Cell<u32>,
}

impl<'t> Parser<'t> {
    pub(crate) fn new(language: &'static Language, text: &'t [u8], lexed: &'t Lexed) -> Self {
        let tokens = lexed.tokens();
        // Grammars create about one node per token, and each takes two events.
        let mut events = scratch::take();
        events.reserve(tokens.len() * 2 + 2);
        Self {
            language,
            text,
            tokens,
            trivia: lexed.trivia_pieces(),
            pos: 0,
            events,
            errors: Vec::new(),
            depth: 0,
            steps: Cell::new(0),
            #[cfg(debug_assertions)]
            fuel: Cell::new(FUEL),
        }
    }

    /// Kind of the token `n` places ahead; EOF past the end.
    ///
    /// # Panics
    ///
    /// In debug builds, when the grammar looks ahead many times without consuming a
    /// token, which means it is stuck in a loop.
    #[inline]
    #[must_use]
    pub fn nth(&self, n: usize) -> SyntaxKind {
        // Counting costs a load and a store on every lookahead, so it is done where tests
        // run, with debug assertions.
        #[cfg(debug_assertions)]
        self.steps.set(self.steps.get() + 1);
        #[cfg(debug_assertions)]
        {
            let fuel = self.fuel.get();
            assert!(fuel > 0, "the parser is not making progress");
            self.fuel.set(fuel - 1);
        }
        self.tokens.get(self.pos + n).map_or(SyntaxKind::EOF, |token| token.kind)
    }

    /// Kind of the token consumed `n` tokens ago, so that `prev(1)` is the last one; EOF
    /// before the start.
    #[inline]
    #[must_use]
    pub fn prev(&self, n: usize) -> SyntaxKind {
        self.pos.checked_sub(n).map_or(SyntaxKind::EOF, |at| self.tokens[at].kind)
    }

    #[inline]
    #[must_use]
    pub fn current(&self) -> SyntaxKind {
        self.nth(0)
    }

    #[inline]
    #[must_use]
    pub fn at(&self, kind: SyntaxKind) -> bool {
        self.current() == kind
    }

    #[inline]
    #[must_use]
    pub fn nth_at(&self, n: usize, kind: SyntaxKind) -> bool {
        self.nth(n) == kind
    }

    #[inline]
    #[must_use]
    pub fn at_set(&self, set: TokenSet) -> bool {
        set.contains(self.current())
    }

    #[inline]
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

    /// Whether the current token is the first on its line, after any spaces and tabs. The
    /// look back is bounded, so that the cost per call is constant; a token behind a longer
    /// run of blanks counts as not first.
    #[must_use]
    pub fn at_first_on_line(&self) -> bool {
        const LIMIT: usize = 256;
        let Some(token) = self.tokens.get(self.pos) else { return false };
        let before = &self.text[..token.start as usize];
        for (back, &byte) in before.iter().rev().take(LIMIT).enumerate() {
            match byte {
                b' ' | b'\t' => {}
                b'\n' => return true,
                _ => return false,
            }
            if back + 1 == before.len() {
                return true;
            }
        }
        before.is_empty()
    }

    /// The text of the current token.
    #[must_use]
    pub fn current_text(&self) -> &'t [u8] {
        &self.text[self.current_range().to_range()]
    }

    /// The text of the token `n` places ahead; empty past the end. Markup grammars, whose
    /// structure depends on tag names, need it before they consume a tag's opening token.
    #[must_use]
    pub fn nth_text(&self, n: usize) -> &'t [u8] {
        if self.pos + n >= self.tokens.len() {
            return &[];
        }
        &self.text[token_range(self.tokens, self.trivia, self.pos + n, self.text).to_range()]
    }

    /// Consumes the current token. At the end of the file this does nothing.
    #[inline]
    pub fn bump(&mut self) {
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
            #[cfg(debug_assertions)]
            self.fuel.set(FUEL);
        }
    }

    /// Consumes EOF, which only the builder does, as the last token of the root.
    pub(crate) fn bump_eof(&mut self) {
        self.pos = self.tokens.len();
    }

    /// Consumes the current token if it has the given kind.
    #[inline]
    pub fn eat(&mut self, kind: SyntaxKind) -> bool {
        let found = self.at(kind);
        if found {
            self.bump();
        }
        found
    }

    /// Consumes a token of the given kind, or reports it missing.
    #[inline]
    pub fn expect(&mut self, kind: SyntaxKind) -> bool {
        let found = self.eat(kind);
        if !found {
            self.expected(kind);
        }
        found
    }

    #[cold]
    fn expected(&mut self, kind: SyntaxKind) {
        self.error(format!("expected {}", self.language.describe(kind)));
    }

    /// Reports an error at the current token, unless one was reported there already: the
    /// first error at a place is the useful one.
    pub fn error(&mut self, message: impl Into<String>) {
        let range = self.current_range();
        if self.errors.last().is_none_or(|last| last.range.start != range.start) {
            self.errors.push(SyntaxError { range, message: message.into() });
        }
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

    /// The significant tokens of the file, EOF last, for grammars that look far ahead.
    #[inline]
    #[must_use]
    pub fn tokens(&self) -> &'t [Token] {
        self.tokens
    }

    /// Index of the current token, for detecting progress.
    #[inline]
    #[must_use]
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Enters one level of nesting, or returns false at `limit`. Each successful call must
    /// be paired with [`Parser::leave`].
    #[inline]
    pub fn enter(&mut self, limit: u32) -> bool {
        let ok = self.depth < limit;
        if ok {
            self.depth += 1;
        }
        ok
    }

    #[inline]
    pub fn leave(&mut self) {
        debug_assert!(self.depth > 0, "leave without enter");
        self.depth -= 1;
    }

    /// Number of token lookups so far. Tests use it to check that parsing is linear. It is
    /// counted only in builds with debug assertions, and zero otherwise.
    #[must_use]
    pub fn steps(&self) -> u64 {
        self.steps.get()
    }

    /// Opens a node at the current position.
    #[inline]
    pub fn start(&mut self) -> Marker {
        let pos = event_index(&self.events);
        self.events.push(Event::Start { kind: TOMBSTONE, forward_parent: 0, token: self.token_index() });
        Marker { pos }
    }

    #[allow(clippy::cast_possible_truncation)]
    #[inline]
    fn token_index(&self) -> u32 {
        // Lexed checked that the text, and with it the token count, fits in 32 bits.
        self.pos as u32
    }
}

/// The index of the next event. A tree cannot hold 2^32 events, which would take 48 GiB.
#[inline]
fn event_index(events: &[Event]) -> u32 {
    #[cold]
    fn too_many() -> ! {
        panic!("syntax trees are limited to 2^32 parser events")
    }
    match u32::try_from(events.len()) {
        Ok(index) => index,
        Err(_) => too_many(),
    }
}

/// A node that has been opened but not finished.
#[derive(Debug)]
#[must_use]
pub struct Marker {
    pos: u32,
}

impl Marker {
    #[inline]
    pub fn complete(self, p: &mut Parser<'_>, kind: SyntaxKind) -> CompletedMarker {
        let Event::Start { kind: slot, .. } = &mut p.events[self.pos as usize] else {
            unreachable!("a marker points at a Start event")
        };
        *slot = kind;
        let finish = event_index(&p.events);
        p.events.push(Event::Finish { token: p.token_index() });
        CompletedMarker { start: self.pos, finish, kind }
    }

    /// Gives up the node; its contents stay where they are.
    #[inline]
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
    #[inline]
    #[must_use]
    pub fn kind(self) -> SyntaxKind {
        self.kind
    }

    /// Opens a new node that starts where this one starts and will contain it.
    #[inline]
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
    #[inline]
    pub fn dissolve(self, p: &mut Parser<'_>) {
        self.set_start_kind(p, TOMBSTONE);
        p.events[self.finish as usize] = Event::Nothing;
    }

    /// Makes this node end where `later` ends, so that it contains everything between them
    /// and the contents of `later`, which disappears. `later` must be a later sibling.
    #[inline]
    pub fn extend_to(self, p: &mut Parser<'_>, later: Self) {
        debug_assert!(self.finish < later.start, "can only extend to a later sibling");
        p.events[self.finish as usize] = Event::Nothing;
        later.set_start_kind(p, TOMBSTONE);
    }

    #[inline]
    fn set_start_kind(self, p: &mut Parser<'_>, new: SyntaxKind) {
        let Event::Start { kind, .. } = &mut p.events[self.start as usize] else {
            unreachable!("a completed marker points at a Start event")
        };
        *kind = new;
    }
}
