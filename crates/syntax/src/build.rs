//! Turning parser events into the tree arrays, in one pass.

use std::mem;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::parser::{Event, TOMBSTONE};
use crate::scratch;
use crate::tree::{Source, index_u32};
use crate::{Language, Lexed, Node, Parser, SyntaxKind, SyntaxTree};

/// The id of the next tree built, see [`SyntaxTree::id`].
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl SyntaxTree {
    /// Parses lexed text with `grammar` and builds the tree.
    ///
    /// The root node of kind `root` is opened before the grammar runs. Whatever tokens the
    /// grammar leaves unconsumed go into an ERROR node, and EOF goes last into the root, so
    /// the root always covers the whole file.
    pub fn parse(
        language: &'static Language,
        text: &[u8],
        lexed: Lexed,
        root: SyntaxKind,
        grammar: impl FnOnce(&mut Parser<'_>),
    ) -> Self {
        Self::parse_counting(language, text, lexed, root, grammar).0
    }

    /// Like [`SyntaxTree::parse`], and also returns how many token lookups the grammar
    /// made, which tests use to check that parsing takes linear time. Lookups are counted
    /// only in builds with debug assertions.
    pub fn parse_counting(
        language: &'static Language,
        text: &[u8],
        mut lexed: Lexed,
        root: SyntaxKind,
        grammar: impl FnOnce(&mut Parser<'_>),
    ) -> (Self, u64) {
        let mut p = Parser::new(language, text, &lexed);
        let file = p.start();
        grammar(&mut p);
        if !p.at_eof() {
            p.error("unexpected text");
            let rest = p.start();
            while !p.at_eof() {
                p.bump();
            }
            rest.complete(&mut p, SyntaxKind::ERROR);
        }
        p.bump_eof();
        file.complete(&mut p, root);
        let steps = p.steps();
        let (events, parse_errors) = (mem::take(&mut p.events), mem::take(&mut p.errors));
        drop(p);
        let mut errors = mem::take(&mut lexed.errors);
        errors.extend(parse_errors);
        errors.sort_by_key(|error| error.range);
        let (nodes, parents) = build_nodes(events, index_u32(lexed.tokens.len()));
        let tokens = scratch::exact(mem::take(&mut lexed.tokens));
        let trivia = scratch::exact(mem::take(&mut lexed.trivia));
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let text = Source::new(text);
        let error_nodes =
            (0..index_u32(nodes.len())).filter(|&id| nodes[id as usize].kind == SyntaxKind::ERROR).collect();
        let tree = Self { language, id, text, tokens, trivia, nodes, parents, errors, error_nodes };
        (tree, steps)
    }
}

/// Builds the preorder node array and the parent array from events.
///
/// A `Start` with a forward parent is processed together with the chain of nodes that
/// were later wrapped around it: they open outermost first, all at the token where the
/// innermost one starts, and their own `Start` events are cleared so they are not opened
/// again. Tombstones open nothing. Should the grammar leave the events unbalanced, the
/// build still succeeds: stray `Finish` events are ignored and open nodes are closed at
/// the end.
fn build_nodes(mut events: Vec<Event>, token_count: u32) -> (Vec<Node>, Vec<u32>) {
    // There are fewer nodes than events, so this makes every node id fit in 32 bits.
    index_u32(events.len());
    let mut builder = Builder { nodes: scratch::take(), parents: scratch::take(), innermost: NONE };
    builder.nodes.reserve(events.len() / 2);
    builder.parents.reserve(events.len() / 2);
    let mut chain = Vec::new();
    for i in 0..events.len() {
        // Events are read in place; only the `Start` events of a chain of forward parents,
        // which come later, are cleared, so that they are not opened again.
        match events[i] {
            Event::Start { kind, forward_parent: 0, token } => {
                if kind != TOMBSTONE {
                    builder.open(kind, token);
                }
            }
            Event::Start { kind, forward_parent, token } => {
                chain.push(kind);
                let (mut at, mut forward) = (i, forward_parent);
                while forward != 0 {
                    at += forward as usize;
                    let Event::Start { kind, forward_parent, .. } =
                        mem::replace(&mut events[at], Event::Nothing)
                    else {
                        unreachable!("a forward parent is a Start event")
                    };
                    chain.push(kind);
                    forward = forward_parent;
                }
                for kind in chain.drain(..).rev().filter(|&kind| kind != TOMBSTONE) {
                    builder.open(kind, token);
                }
            }
            Event::Finish { token } => {
                debug_assert!(builder.innermost != NONE, "unbalanced Finish event");
                builder.close(token);
            }
            Event::Nothing => {}
        }
    }
    debug_assert!(builder.innermost == NONE, "unfinished nodes");
    while builder.innermost != NONE {
        builder.close(token_count);
    }
    scratch::give(events);
    (scratch::exact(builder.nodes), scratch::exact(builder.parents))
}

/// The parent of the root, and the innermost open node when none is open.
const NONE: u32 = u32::MAX;

struct Builder {
    nodes: Vec<Node>,
    parents: Vec<u32>,
    /// The innermost node opened and not yet closed. The nodes open around it are its
    /// ancestors, so the parent array leads from it to them and no stack is kept.
    innermost: u32,
}

impl Builder {
    fn open(&mut self, kind: SyntaxKind, first_token: u32) {
        let id = self.next_id();
        self.parents.push(self.innermost);
        self.innermost = id;
        self.nodes.push(Node { kind, subtree_end: 0, first_token, end_token: 0 });
    }

    fn close(&mut self, end_token: u32) {
        if self.innermost != NONE {
            let subtree_end = self.next_id();
            let id = self.innermost as usize;
            let node = &mut self.nodes[id];
            node.subtree_end = subtree_end;
            node.end_token = end_token;
            self.innermost = self.parents[id];
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn next_id(&self) -> u32 {
        self.nodes.len() as u32
    }
}
