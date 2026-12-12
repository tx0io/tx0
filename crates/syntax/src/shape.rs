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

/// For every node of a tree, its nearest ancestor of some kinds, such as the function a
/// statement is in, found in one pass over the tree. Asking each node's ancestors instead
/// takes time in the depth of the node, and on an `else if` chain, which nests each branch
/// in the one before, in the square of the chain.
#[derive(Debug)]
pub struct Nearest {
    tree: u64,
    /// For each node, the node or the ancestor of it whose parent is of the kinds.
    below: Vec<u32>,
}

impl Nearest {
    /// The nearest ancestors of the kinds `kinds`, the node itself left out.
    #[must_use]
    pub fn new(tree: &crate::SyntaxTree, kinds: &[SyntaxKind]) -> Self {
        let mut below = vec![u32::MAX; tree.nodes.len()];
        // Nodes are in preorder, so a parent comes before its children.
        for id in 1..tree.nodes.len() {
            let parent = tree.parents[id];
            below[id] = if kinds.contains(&tree.nodes[parent as usize].kind) {
                crate::tree::index_u32(id)
            } else {
                below[parent as usize]
            };
        }
        Self { tree: tree.id(), below }
    }

    /// The nearest ancestor of `node` of one of the kinds, if it has one.
    ///
    /// # Panics
    ///
    /// If `node` is of another tree than the one this was made for.
    #[must_use]
    pub fn of<'a>(&self, node: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
        self.child_of(node)?.parent()
    }

    /// The node or the ancestor of it whose parent is the nearest ancestor of one of the
    /// kinds, if there is one: the child of [`Nearest::of`] on the way down to `node`.
    ///
    /// # Panics
    ///
    /// If `node` is of another tree than the one this was made for.
    #[must_use]
    pub fn child_of<'a>(&self, node: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
        let tree = node.tree();
        assert_eq!(tree.id(), self.tree, "a node of another tree");
        let below = self.below[node.id().0 as usize];
        (below != u32::MAX).then(|| tree.node(crate::NodeId(below)))
    }
}

/// A value for every node of a tree, indexed by node id, each made by `value` from the node
/// and the value of its parent, in one pass: what rules would learn by walking up from each
/// node, which on an `else if` chain, each branch nested in the one before, takes time in
/// the square of the chain. The root gets `value` of itself and `root`.
pub fn inherited<T: Clone>(
    tree: &crate::SyntaxTree,
    root: T,
    mut value: impl FnMut(SyntaxNode<'_>, &T) -> T,
) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(tree.nodes.len());
    out.push(value(tree.root(), &root));
    // Nodes are in preorder, so a parent comes before its children.
    for id in 1..tree.nodes.len() {
        let above = out[tree.parents[id] as usize].clone();
        out.push(value(tree.node(crate::NodeId(crate::tree::index_u32(id))), &above));
    }
    out
}

/// The nearest ancestor of `node` of one of the kinds `kinds`, the node itself left out, as
/// `node.ancestors().find(..)` finds it, for helpers that rules call on many nodes, such
/// as the function a statement is in. See [`child_of_nearest`] for the cost.
#[must_use]
pub fn nearest<'a>(node: SyntaxNode<'a>, kinds: &'static [SyntaxKind]) -> Option<SyntaxNode<'a>> {
    child_of_nearest(node, kinds)?.parent()
}

/// The node or the ancestor of it whose parent is of one of the kinds `kinds`, the first on
/// the way up: the child of [`nearest`] on the way down to `node`, such as the statement of
/// a block that a node is in.
///
/// The first ancestors are asked directly. Past them, the answer comes from a [`Nearest`]
/// of the tree, made once and kept for the thread's later questions about the same tree
/// and kinds, so that the branches of a long `else if` chain, each nested in the one
/// before, take linear time together rather than time in the square of the chain.
#[must_use]
pub fn child_of_nearest<'a>(node: SyntaxNode<'a>, kinds: &'static [SyntaxKind]) -> Option<SyntaxNode<'a>> {
    use std::cell::RefCell;
    use std::rc::Rc;
    /// Ancestors asked directly; real code seldom nests deeper.
    const DIRECT: usize = 32;
    /// Tables kept per thread: one per helper and tree in use.
    const KEPT: usize = 8;
    /// A table, with the tree and the kinds it is for.
    type Kept = (u64, &'static [SyntaxKind], Rc<Nearest>);
    thread_local! {
        static TABLES: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
    }
    let mut at = node;
    for _ in 0..DIRECT {
        let parent = at.parent()?;
        if kinds.contains(&parent.kind()) {
            return Some(at);
        }
        at = parent;
    }
    let tree = node.tree();
    let table = TABLES.with(|tables| {
        let mut tables = tables.borrow_mut();
        if let Some(at) = tables.iter().position(|(id, k, _)| *id == tree.id() && *k == kinds) {
            let entry = tables.remove(at);
            let table = Rc::clone(&entry.2);
            tables.push(entry);
            return table;
        }
        if tables.len() == KEPT {
            tables.remove(0);
        }
        let table = Rc::new(Nearest::new(tree, kinds));
        tables.push((tree.id(), kinds, Rc::clone(&table)));
        table
    });
    table.child_of(node)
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
pub fn recovered(node: SyntaxNode<'_>, statement_lists: &'static [SyntaxKind]) -> bool {
    let statement = child_of_nearest(node, statement_lists);
    let Some(statement) = statement else { return false };
    if statement.has_error() {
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
