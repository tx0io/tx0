//! Copyable handles into a tree. Navigation is index arithmetic on the flat arrays and
//! never allocates, except for the stack of a [`Preorder`] walk.

use std::fmt;
use std::ops::Range;

use crate::tree::index_u32;
use crate::{Node, NodeId, SyntaxKind, SyntaxTree, TextRange, TokenId, TriviaClass};

#[derive(Clone, Copy)]
pub struct SyntaxNode<'a> {
    tree: &'a SyntaxTree,
    id: NodeId,
}

impl<'a> SyntaxNode<'a> {
    pub(crate) fn new(tree: &'a SyntaxTree, id: NodeId) -> Self {
        Self { tree, id }
    }

    #[must_use]
    pub fn tree(self) -> &'a SyntaxTree {
        self.tree
    }

    #[must_use]
    pub fn id(self) -> NodeId {
        self.id
    }

    #[must_use]
    pub fn kind(self) -> SyntaxKind {
        self.raw().kind
    }

    fn raw(self) -> &'a Node {
        &self.tree.nodes[self.id.index()]
    }

    #[must_use]
    pub fn parent(self) -> Option<Self> {
        self.tree.parent_of(self.id).map(|id| Self::new(self.tree, id))
    }

    /// The parent, its parent, and so on up to the root.
    pub fn ancestors(self) -> impl Iterator<Item = Self> + 'a {
        std::iter::successors(self.parent(), |node| node.parent())
    }

    /// Child nodes, in order. Each step skips a whole subtree.
    #[must_use]
    pub fn children(self) -> Children<'a> {
        Children { tree: self.tree, next: self.id.0 + 1, end: self.raw().subtree_end }
    }

    #[must_use]
    pub fn first_child(self) -> Option<Self> {
        self.children().next()
    }

    /// The first child of the given kind.
    #[must_use]
    pub fn child(self, kind: SyntaxKind) -> Option<Self> {
        self.children().find(|child| child.kind() == kind)
    }

    /// The child of the same parent right before this one. In preorder the node before
    /// this one is the parent or inside that sibling, so it is found in the depth of the
    /// tree, not the number of siblings.
    #[must_use]
    pub fn prev_sibling(self) -> Option<Self> {
        let parent = self.parent()?;
        let mut at = self.id.0.checked_sub(1)?;
        while at != parent.id.0 {
            let up = self.tree.parents[at as usize];
            if up == parent.id.0 {
                return Some(Self::new(self.tree, NodeId(at)));
            }
            at = up;
        }
        None
    }

    #[must_use]
    pub fn next_sibling(self) -> Option<Self> {
        let parent = self.parent()?;
        let next = self.raw().subtree_end;
        (next < parent.raw().subtree_end).then(|| Self::new(self.tree, NodeId(next)))
    }

    /// Child nodes and the tokens between them, in text order.
    #[must_use]
    pub fn elements(self) -> Elements<'a> {
        let raw = self.raw();
        Elements { children: self.children(), token: raw.first_token, end_token: raw.end_token }
    }

    /// Tokens directly inside this node, not inside a child.
    pub fn child_tokens(self) -> impl Iterator<Item = SyntaxToken<'a>> + 'a {
        self.elements().filter_map(Element::into_token)
    }

    /// The first token of the given kind directly inside this node.
    #[must_use]
    pub fn child_token(self, kind: SyntaxKind) -> Option<SyntaxToken<'a>> {
        // Rules ask this of many nodes, so the runs of tokens between the children are
        // searched directly rather than through `elements`.
        let (tree, raw) = (self.tree, self.raw());
        let (mut token, mut child) = (raw.first_token, self.id.0 + 1);
        loop {
            let run_end =
                if child < raw.subtree_end { tree.nodes[child as usize].first_token } else { raw.end_token };
            if let Some(found) = (token..run_end).find(|&id| tree.tokens[id as usize].kind == kind) {
                return Some(SyntaxToken::new(tree, TokenId(found)));
            }
            if child >= raw.subtree_end {
                return None;
            }
            let node = &tree.nodes[child as usize];
            (token, child) = (node.end_token, node.subtree_end);
        }
    }

    /// Whether this node or a node below it is an ERROR node, which the parser makes where it
    /// recovered. Takes time in the logarithm of the number of ERROR nodes of the tree, not
    /// in the size of the subtree.
    #[must_use]
    pub fn has_error(self) -> bool {
        let errors = &self.tree.error_nodes;
        let first = errors.partition_point(|&id| id < self.id.0);
        errors.get(first).is_some_and(|&id| id < self.raw().subtree_end)
    }

    /// This node and all nodes below it, in preorder.
    pub fn descendants(self) -> impl Iterator<Item = Self> + 'a {
        let tree = self.tree;
        let ids = self.id.0..self.raw().subtree_end;
        // A walk counts against the budget of work of the file (see `tx0_budget`), as a whole
        // when it starts, which costs nothing per node.
        tx0_budget::step(ids.end - ids.start);
        ids.map(move |id| Self::new(tree, NodeId(id)))
    }

    /// Every node and token of the subtree, in text order.
    #[must_use]
    pub fn preorder(self) -> Preorder<'a> {
        let raw = self.raw();
        tx0_budget::step((raw.subtree_end - self.id.0) + (raw.end_token - raw.first_token));
        Preorder {
            tree: self.tree,
            root: self,
            next: self.id.0,
            token: self.raw().first_token,
            stack: Vec::new(),
        }
    }

    /// The significant tokens of the subtree.
    #[must_use]
    pub fn token_ids(self) -> Range<u32> {
        let raw = self.raw();
        raw.first_token..raw.end_token
    }

    pub fn tokens(self) -> impl Iterator<Item = SyntaxToken<'a>> + 'a {
        let tree = self.tree;
        let ids = self.token_ids();
        tx0_budget::step(ids.end - ids.start);
        ids.map(move |id| SyntaxToken::new(tree, TokenId(id)))
    }

    #[must_use]
    pub fn first_token(self) -> Option<SyntaxToken<'a>> {
        self.tokens().next()
    }

    #[must_use]
    pub fn last_token(self) -> Option<SyntaxToken<'a>> {
        let ids = self.token_ids();
        (!ids.is_empty()).then(|| SyntaxToken::new(self.tree, TokenId(ids.end - 1)))
    }

    /// From the start of the first token to the end of the last, without the trivia before
    /// the first token. A node without tokens has an empty range where its next token
    /// starts.
    #[must_use]
    pub fn text_range(self) -> TextRange {
        let ids = self.token_ids();
        let start = self.tree.tokens[ids.start as usize].start;
        if ids.is_empty() {
            return TextRange::empty(start);
        }
        TextRange::new(start, self.tree.token_range(ids.end as usize - 1).end)
    }

    #[must_use]
    pub fn text(self) -> &'a [u8] {
        &self.tree.text.bytes()[self.text_range().to_range()]
    }

    /// The text of the node as a string, if it is valid UTF-8 (see
    /// [`SyntaxTree::text_str`]).
    #[must_use]
    pub fn text_str(self) -> Option<&'a str> {
        self.tree.text_str(self.text_range())
    }

    /// The smallest node in this subtree whose text contains `start..end`, going down to the
    /// first child that contains it at each level; `None` if this node does not.
    ///
    /// A range that is not empty lies in at most one child of each node, since children do
    /// not overlap, and every node that holds it holds the first token that ends after its
    /// start. So it is found up from that token, in the depth of the tree, instead of by
    /// looking through the children of each level, which for a node of thousands of
    /// children took their number for every range.
    #[must_use]
    pub fn covering(self, start: u32, end: u32) -> Option<Self> {
        let range = self.text_range();
        if !(range.start <= start && end <= range.end) {
            return None;
        }
        if start < end {
            let token = self.tree.token_at_offset(start).id;
            let mut node = self.descend_to(token);
            loop {
                let range = node.text_range();
                if range.start <= start && end <= range.end {
                    return Some(node);
                }
                node = node.parent()?;
            }
        }
        let mut node = self;
        while let Some(child) =
            node.children().find(|c| c.text_range().start <= start && end <= c.text_range().end)
        {
            node = child;
        }
        Some(node)
    }

    /// The smallest node in this subtree that contains token `id`, if the subtree does.
    #[must_use]
    pub fn token_parent(self, id: TokenId) -> Option<Self> {
        self.token_ids().contains(&id.0).then(|| self.descend_to(id))
    }

    /// The smallest node in this subtree that contains token `id`, or this node.
    ///
    /// Nodes in preorder start at tokens that never decrease, so the last node of the
    /// subtree that starts at or before the token is found by binary search. The smallest
    /// node containing the token is that node or one of its ancestors: any node after it
    /// in preorder starts later, and a node it is not inside ends before it starts. That
    /// takes logarithmic time and the depth of the tree, however wide the nodes are.
    fn descend_to(self, id: TokenId) -> Self {
        let nodes = &self.tree.nodes;
        let (start, end) = (self.id.index(), self.raw().subtree_end as usize);
        let before = nodes[start..end].partition_point(|n| n.first_token <= id.0);
        let Some(mut at) = (start + before).checked_sub(1).filter(|&at| at >= start) else { return self };
        while at > start && !(nodes[at].first_token <= id.0 && id.0 < nodes[at].end_token) {
            at = self.tree.parents[at] as usize;
        }
        Self::new(self.tree, NodeId(index_u32(at)))
    }
}

impl PartialEq for SyntaxNode<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.tree, other.tree) && self.id == other.id
    }
}

impl Eq for SyntaxNode<'_> {}

impl fmt::Debug for SyntaxNode<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.tree.language.kind_name(self.kind()), self.text_range())
    }
}

#[derive(Clone, Copy)]
pub struct SyntaxToken<'a> {
    tree: &'a SyntaxTree,
    id: TokenId,
}

impl<'a> SyntaxToken<'a> {
    pub(crate) fn new(tree: &'a SyntaxTree, id: TokenId) -> Self {
        Self { tree, id }
    }

    #[must_use]
    pub fn tree(self) -> &'a SyntaxTree {
        self.tree
    }

    #[must_use]
    pub fn id(self) -> TokenId {
        self.id
    }

    #[must_use]
    pub fn kind(self) -> SyntaxKind {
        self.tree.tokens[self.id.index()].kind
    }

    #[must_use]
    pub fn text_range(self) -> TextRange {
        self.tree.token_range(self.id.index())
    }

    /// The bytes of the token. Inserted tokens, such as automatic semicolons, are empty.
    #[must_use]
    pub fn text(self) -> &'a [u8] {
        &self.tree.text.bytes()[self.text_range().to_range()]
    }

    /// The text of the token as a string, if it is valid UTF-8 (see
    /// [`SyntaxTree::text_str`]).
    #[must_use]
    pub fn text_str(self) -> Option<&'a str> {
        self.tree.text_str(self.text_range())
    }

    /// Whitespace and comments between the previous token and this one.
    pub fn leading_trivia(self) -> impl Iterator<Item = TriviaPiece<'a>> + 'a {
        let (tree, owner) = (self.tree, self.id.index());
        tree.leading_trivia(owner).map(move |piece| TriviaPiece { tree, owner, piece })
    }

    /// The smallest node containing this token. The root contains every token.
    #[must_use]
    pub fn parent(self) -> SyntaxNode<'a> {
        self.tree.root().descend_to(self.id)
    }

    #[must_use]
    pub fn next_token(self) -> Option<Self> {
        let next = self.id.index() + 1;
        (next < self.tree.tokens.len()).then(|| Self::new(self.tree, TokenId(index_u32(next))))
    }

    #[must_use]
    pub fn prev_token(self) -> Option<Self> {
        self.id.0.checked_sub(1).map(|prev| Self::new(self.tree, TokenId(prev)))
    }
}

impl PartialEq for SyntaxToken<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.tree, other.tree) && self.id == other.id
    }
}

impl Eq for SyntaxToken<'_> {}

impl fmt::Debug for SyntaxToken<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.tree.language.kind_name(self.kind()), self.text_range())
    }
}

#[derive(Clone, Copy)]
pub struct TriviaPiece<'a> {
    tree: &'a SyntaxTree,
    owner: usize,
    piece: usize,
}

impl<'a> TriviaPiece<'a> {
    #[must_use]
    pub fn kind(self) -> SyntaxKind {
        self.tree.trivia[self.piece].kind
    }

    #[must_use]
    pub fn class(self) -> TriviaClass {
        self.tree.trivia[self.piece].class
    }

    #[must_use]
    pub fn text_range(self) -> TextRange {
        self.tree.trivia_range(self.owner, self.piece)
    }

    #[must_use]
    pub fn text(self) -> &'a [u8] {
        &self.tree.text.bytes()[self.text_range().to_range()]
    }
}

impl fmt::Debug for TriviaPiece<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.tree.language.kind_name(self.kind()), self.text_range())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element<'a> {
    Node(SyntaxNode<'a>),
    Token(SyntaxToken<'a>),
}

impl<'a> Element<'a> {
    #[must_use]
    pub fn kind(self) -> SyntaxKind {
        match self {
            Self::Node(node) => node.kind(),
            Self::Token(token) => token.kind(),
        }
    }

    #[must_use]
    pub fn into_node(self) -> Option<SyntaxNode<'a>> {
        match self {
            Self::Node(node) => Some(node),
            Self::Token(_) => None,
        }
    }

    #[must_use]
    pub fn into_token(self) -> Option<SyntaxToken<'a>> {
        match self {
            Self::Node(_) => None,
            Self::Token(token) => Some(token),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Children<'a> {
    tree: &'a SyntaxTree,
    next: u32,
    end: u32,
}

impl<'a> Iterator for Children<'a> {
    type Item = SyntaxNode<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.end {
            return None;
        }
        let id = NodeId(self.next);
        self.next = self.tree.nodes[id.index()].subtree_end;
        Some(SyntaxNode::new(self.tree, id))
    }
}

#[derive(Clone, Debug)]
pub struct Elements<'a> {
    children: Children<'a>,
    token: u32,
    end_token: u32,
}

impl<'a> Iterator for Elements<'a> {
    type Item = Element<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let tree = self.children.tree;
        let next_child =
            (self.children.next < self.children.end).then(|| &tree.nodes[self.children.next as usize]);
        let token_end = next_child.map_or(self.end_token, |child| child.first_token);
        if self.token < token_end {
            self.token += 1;
            return Some(Element::Token(SyntaxToken::new(tree, TokenId(self.token - 1))));
        }
        let child = self.children.next()?;
        self.token = child.raw().end_token;
        Some(Element::Node(child))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkEvent<'a> {
    Enter(SyntaxNode<'a>),
    Token(SyntaxToken<'a>),
    Leave(SyntaxNode<'a>),
}

/// A walk over a subtree that enters each node, yields its tokens and children in text
/// order, and leaves it.
#[derive(Clone, Debug)]
pub struct Preorder<'a> {
    tree: &'a SyntaxTree,
    root: SyntaxNode<'a>,
    /// The next node to enter. Nodes are entered in array order, so this only grows.
    next: u32,
    token: u32,
    stack: Vec<u32>,
}

impl<'a> Iterator for Preorder<'a> {
    type Item = WalkEvent<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let tree = self.tree;
        let Some(&open) = self.stack.last() else {
            if self.next != self.root.id.0 {
                return None;
            }
            self.stack.push(self.next);
            self.next += 1;
            return Some(WalkEvent::Enter(self.root));
        };
        let node = &tree.nodes[open as usize];
        let child = (self.next < node.subtree_end).then_some(self.next);
        let token_end = child.map_or(node.end_token, |child| tree.nodes[child as usize].first_token);
        if self.token < token_end {
            self.token += 1;
            return Some(WalkEvent::Token(SyntaxToken::new(tree, TokenId(self.token - 1))));
        }
        if let Some(child) = child {
            self.stack.push(child);
            self.next += 1;
            return Some(WalkEvent::Enter(SyntaxNode::new(tree, NodeId(child))));
        }
        self.stack.pop();
        Some(WalkEvent::Leave(SyntaxNode::new(tree, NodeId(open))))
    }
}
