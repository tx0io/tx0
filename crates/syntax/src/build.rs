//! Turning parser events into the tree arrays, in one pass.

use std::mem;

use crate::parser::{Event, TOMBSTONE};
use crate::tree::index_u32;
use crate::{Language, Lexed, Node, Parser, SyntaxKind, SyntaxTree};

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
    /// made, which tests use to check that parsing takes linear time.
    pub fn parse_counting(
        language: &'static Language,
        text: &[u8],
        lexed: Lexed,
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
        p.events.push(Event::Token);
        file.complete(&mut p, root);
        let steps = p.steps();
        let (events, parse_errors) = (mem::take(&mut p.events), mem::take(&mut p.errors));
        let Lexed { tokens, trivia, mut errors, .. } = lexed;
        errors.extend(parse_errors);
        errors.sort_by_key(|error| error.range);
        let (nodes, parents) = build_nodes(events, tokens.len());
        let tree = Self { language, text: text.into(), tokens, trivia, nodes, parents, errors };
        (tree, steps)
    }
}

/// Builds the preorder node array and the parent array from events.
///
/// A `Start` with a forward parent is processed together with the chain of nodes that
/// were later wrapped around it: they open outermost first, and their own `Start` events
/// are cleared so they are not opened again. Tombstones open nothing. Should the grammar
/// leave the events unbalanced, the build still succeeds: stray `Finish` events are
/// ignored and open nodes are closed at the end.
fn build_nodes(mut events: Vec<Event>, token_count: usize) -> (Vec<Node>, Vec<u32>) {
    let mut nodes: Vec<Node> = Vec::with_capacity(events.len() / 3);
    let mut parents = Vec::with_capacity(nodes.capacity());
    let mut open: Vec<u32> = Vec::new();
    let mut chain = Vec::new();
    let mut token = 0;
    for i in 0..events.len() {
        match mem::replace(&mut events[i], Event::Nothing) {
            Event::Start { kind, forward_parent } => {
                chain.push(kind);
                let (mut at, mut forward) = (i, forward_parent);
                while forward != 0 {
                    at += forward as usize;
                    let Event::Start { kind, forward_parent } = mem::replace(&mut events[at], Event::Nothing)
                    else {
                        unreachable!("a forward parent is a Start event")
                    };
                    chain.push(kind);
                    forward = forward_parent;
                }
                for kind in chain.drain(..).rev().filter(|&kind| kind != TOMBSTONE) {
                    parents.push(open.last().copied().unwrap_or(u32::MAX));
                    open.push(index_u32(nodes.len()));
                    nodes.push(Node { kind, subtree_end: 0, first_token: token, end_token: 0 });
                }
            }
            Event::Finish => {
                debug_assert!(!open.is_empty(), "unbalanced Finish event");
                if let Some(id) = open.pop() {
                    let end = index_u32(nodes.len());
                    close(&mut nodes[id as usize], end, token);
                }
            }
            Event::Token => token += 1,
            Event::Nothing => {}
        }
    }
    debug_assert!(open.is_empty(), "unfinished nodes");
    debug_assert_eq!(token as usize, token_count, "every token is consumed once");
    let end = index_u32(nodes.len());
    for id in open.into_iter().rev() {
        close(&mut nodes[id as usize], end, token);
    }
    (nodes, parents)
}

fn close(node: &mut Node, subtree_end: u32, end_token: u32) {
    node.subtree_end = subtree_end;
    node.end_token = end_token;
}
