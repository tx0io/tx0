//! Questions about the shape of a tree that rules of every language ask. Each language
//! binds them to its own kinds, such as its kind of parenthesized expression.

use crate::{SyntaxKind, SyntaxNode};

/// Whether two nodes are written with the same tokens, so that they say the same whatever
/// their layout and comments.
#[must_use]
pub fn same_tokens(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    fn significant(n: SyntaxNode<'_>) -> impl Iterator<Item = (SyntaxKind, &[u8])> {
        n.tokens().filter(|t| !t.text().is_empty()).map(|t| (t.kind(), t.text()))
    }
    significant(a).eq(significant(b))
}

/// A hash of the tokens of a node, the same for nodes that [`same_tokens`] finds the same, so
/// that many nodes are compared through a map rather than each with every other.
#[must_use]
pub fn tokens_hash(n: SyntaxNode<'_>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    for t in n.tokens().filter(|t| !t.text().is_empty()) {
        t.kind().hash(&mut hasher);
        t.text().hash(&mut hasher);
    }
    hasher.finish()
}

/// Nodes seen so far, such as the conditions of an `else if` chain, found again by their
/// tokens through a hash, so that a chain of n nodes takes time in n, not n². By default
/// nodes are the same as [`same_tokens`] finds them; [`SeenTokens::with`] takes a language's
/// own comparison and a hash that agrees with it.
#[derive(Debug)]
pub struct SeenTokens<'a> {
    by_hash: std::collections::HashMap<u64, Vec<SyntaxNode<'a>>>,
    len: usize,
    hash: fn(SyntaxNode<'_>) -> u64,
    same: fn(SyntaxNode<'_>, SyntaxNode<'_>) -> bool,
}

impl Default for SeenTokens<'_> {
    fn default() -> Self {
        Self::with(tokens_hash, same_tokens)
    }
}

impl<'a> SeenTokens<'a> {
    /// Nodes compared by `same`. `hash` must give the same value for any two nodes that
    /// `same` finds the same.
    #[must_use]
    pub fn with(hash: fn(SyntaxNode<'_>) -> u64, same: fn(SyntaxNode<'_>, SyntaxNode<'_>) -> bool) -> Self {
        Self { by_hash: std::collections::HashMap::new(), len: 0, hash, same }
    }

    /// The first node seen that is the same as `node`.
    #[must_use]
    pub fn find(&self, node: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
        let same = self.same;
        self.by_hash.get(&(self.hash)(node))?.iter().copied().find(|seen| same(*seen, node))
    }

    pub fn push(&mut self, node: SyntaxNode<'a>) {
        self.by_hash.entry((self.hash)(node)).or_default().push(node);
        self.len += 1;
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// The node inside any number of nodes of kind `wrapper`, such as parentheses around an
/// expression. A wrapper without a child node, which only an error leaves, is kept.
#[must_use]
pub fn innermost(mut node: SyntaxNode<'_>, wrapper: SyntaxKind) -> SyntaxNode<'_> {
    while node.kind() == wrapper {
        match node.first_child() {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// Whether the parser had to recover from an error in the statement around `node`, or
/// right before it, so that the statement may not mean what it seems to. The statement is
/// the node itself or its nearest ancestor whose parent is of one of the kinds of
/// `statement_lists`, such as blocks and class bodies.
#[must_use]
pub fn recovered(node: SyntaxNode<'_>, statement_lists: &[SyntaxKind]) -> bool {
    let statement = std::iter::once(node)
        .chain(node.ancestors())
        .find(|n| n.parent().is_some_and(|p| statement_lists.contains(&p.kind())));
    let Some(statement) = statement else { return false };
    if statement.descendants().any(|d| d.kind() == SyntaxKind::ERROR) {
        return true;
    }
    statement.prev_sibling().is_some_and(|c| c.kind() == SyntaxKind::ERROR)
}

/// The length in characters to which [`snippet`] cuts the code it quotes.
pub const SNIPPET_LEN: usize = 60;

/// The text of a node on one line, each run of whitespace made one space, and cut to
/// [`SNIPPET_LEN`] characters ending in `...` when longer, as messages quote code of any
/// size. Only the start of a long node is read, so the cost does not grow with its size.
#[must_use]
pub fn snippet(node: SyntaxNode<'_>) -> String {
    const READ: usize = 1024;
    let bytes = node.text();
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(READ)]);
    let mut out = String::new();
    for word in start.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
        if out.len() > 2 * SNIPPET_LEN {
            break;
        }
    }
    if out.chars().count() > SNIPPET_LEN || bytes.len() > READ {
        let cut: String = out.chars().take(SNIPPET_LEN - 3).collect();
        return format!("{cut}...");
    }
    out
}

/// The nodes under `root` in preorder, without `root` itself; the children of a node are left
/// out when `enter` is false for it. Walks with a stack of its own, so deep trees are fine.
pub fn descendants_within<'a>(
    root: SyntaxNode<'a>,
    enter: impl Fn(SyntaxNode<'a>) -> bool,
) -> impl Iterator<Item = SyntaxNode<'a>> {
    let mut stack: Vec<SyntaxNode<'a>> = root.first_child().into_iter().collect();
    std::iter::from_fn(move || {
        let node = stack.pop()?;
        if let Some(next) = node.next_sibling() {
            stack.push(next);
        }
        if enter(node)
            && let Some(child) = node.first_child()
        {
            stack.push(child);
        }
        Some(node)
    })
}
