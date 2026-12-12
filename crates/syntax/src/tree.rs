use std::fmt;
use std::ops::Range;

use crate::{Language, SyntaxKind, SyntaxNode, SyntaxToken};

/// A significant token. Its text runs from `start` to the start of whatever follows it in
/// the file, so the length is not stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: SyntaxKind,
    /// What the lexer noted about the token for its own grammar, such as whether a line
    /// break comes before it; zero where a language notes nothing. It fills padding, so a
    /// token takes no more room for it.
    pub flags: u8,
    pub start: u32,
    /// Index of the first trivia piece before this token. The pieces up to the next
    /// token's `trivia` lead this token.
    pub trivia: u32,
}

/// Whitespace or a comment. Trivia is kept outside the node array: each piece belongs to
/// the significant token that follows it, and the trivia at the end of a file belongs to
/// the EOF token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trivia {
    pub kind: SyntaxKind,
    pub class: TriviaClass,
    pub start: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriviaClass {
    Whitespace,
    Comment,
    /// A comment that changes what the code means, such as `//go:noinline`. Directives
    /// are part of the syntax fingerprint; other trivia is not.
    Directive,
}

/// A node in preorder. Its children start at the next index, and its subtree ends at
/// `subtree_end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node {
    pub kind: SyntaxKind,
    pub subtree_end: u32,
    /// The significant tokens of the subtree are `first_token..end_token`.
    pub first_token: u32,
    pub end_token: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct NodeId(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TokenId(pub u32);

impl NodeId {
    pub const ROOT: Self = Self(0);

    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl TokenId {
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// A range of byte offsets.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TextRange {
    pub start: u32,
    pub end: u32,
}

impl TextRange {
    /// # Panics
    ///
    /// If `end` is before `start`.
    #[must_use]
    pub const fn new(start: u32, end: u32) -> Self {
        assert!(start <= end, "range ends before it starts");
        Self { start, end }
    }

    #[must_use]
    pub const fn empty(at: u32) -> Self {
        Self { start: at, end: at }
    }

    #[must_use]
    pub const fn len(self) -> u32 {
        self.end - self.start
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }

    #[must_use]
    pub const fn contains(self, offset: u32) -> bool {
        self.start <= offset && offset < self.end
    }

    #[must_use]
    pub const fn to_range(self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}

impl fmt::Debug for TextRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", self.start, self.end)
    }
}

impl fmt::Display for TextRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", self.start, self.end)
    }
}

/// A problem found by the lexer or parser. Errors are kept beside the tree, not in it: the
/// tree stays complete, with unexpected tokens wrapped in [`SyntaxKind::ERROR`] nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub range: TextRange,
    pub message: String,
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.range, self.message)
    }
}

/// The lossless syntax tree of one file.
///
/// The tree is a few flat arrays, written once by the builder and immutable afterwards.
/// Tokens and trivia pieces together cover the text without gaps or overlaps, so printing
/// them gives back the input bytes exactly, valid UTF-8 or not. The node array holds the
/// nodes in preorder and refers to tokens only by index; it depends on the sequence of
/// significant tokens alone, never on byte offsets or trivia.
#[derive(Clone)]
pub struct SyntaxTree {
    pub(crate) language: &'static Language,
    /// Distinct for every tree built in the process; a clone keeps it.
    pub(crate) id: u64,
    pub(crate) text: Source,
    pub(crate) tokens: Vec<Token>,
    pub(crate) trivia: Vec<Trivia>,
    pub(crate) nodes: Vec<Node>,
    /// Parent of each node; the root's parent is `u32::MAX`.
    pub(crate) parents: Vec<u32>,
    pub(crate) errors: Vec<SyntaxError>,
    /// The ids of the ERROR nodes in preorder, so that whether a subtree holds one is a
    /// search, not a walk: on a chain as deep as it is long, a walk for each link would
    /// take time in the square of the chain.
    pub(crate) error_nodes: Vec<u32>,
}

impl SyntaxTree {
    #[must_use]
    pub fn language(&self) -> &'static Language {
        self.language
    }

    /// A number that no other tree built in this process has; a clone has the same one, as
    /// it has the same contents. Later stages key what they compute about a tree by it.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    #[must_use]
    pub fn text(&self) -> &[u8] {
        self.text.bytes()
    }

    /// The text in `range` as a string, if it is valid UTF-8. On a tree of a valid UTF-8
    /// file, which is every tree a check builds, this is a slice of the text checked once
    /// when the tree was built, not again for each call.
    #[must_use]
    pub fn text_str(&self, range: TextRange) -> Option<&str> {
        match &self.text {
            Source::Str(text) => text.get(range.to_range()),
            Source::Bytes(text) => std::str::from_utf8(text.get(range.to_range())?).ok(),
        }
    }

    /// The significant tokens, ending with EOF.
    #[must_use]
    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }

    #[must_use]
    pub fn trivia(&self) -> &[Trivia] {
        &self.trivia
    }

    /// The nodes in preorder. The root is at index 0 and covers all tokens.
    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    #[must_use]
    pub fn errors(&self) -> &[SyntaxError] {
        &self.errors
    }

    #[must_use]
    pub fn root(&self) -> SyntaxNode<'_> {
        SyntaxNode::new(self, NodeId::ROOT)
    }

    /// # Panics
    ///
    /// If there is no such node.
    #[must_use]
    pub fn node(&self, id: NodeId) -> SyntaxNode<'_> {
        assert!(id.index() < self.nodes.len(), "no node {}", id.0);
        SyntaxNode::new(self, id)
    }

    /// # Panics
    ///
    /// If there is no such token.
    #[must_use]
    pub fn token(&self, id: TokenId) -> SyntaxToken<'_> {
        assert!(id.index() < self.tokens.len(), "no token {}", id.0);
        SyntaxToken::new(self, id)
    }

    /// The token whose text contains `offset`. Offsets inside trivia give the token that
    /// the trivia belongs to, offsets at or past the end give EOF.
    #[must_use]
    pub fn token_at_offset(&self, offset: u32) -> SyntaxToken<'_> {
        // Token ends never decrease, so the first token ending after `offset` is found by
        // binary search.
        let (mut low, mut high) = (0, self.tokens.len() - 1);
        while low < high {
            let mid = low + (high - low) / 2;
            if self.token_range(mid).end <= offset {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        SyntaxToken::new(self, TokenId(index_u32(low)))
    }

    /// The text of the whole tree, rebuilt from tokens and trivia. It equals the input.
    #[must_use]
    pub fn print(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.text.bytes().len());
        for index in 0..self.tokens.len() {
            for piece in self.leading_trivia(index) {
                out.extend_from_slice(&self.text.bytes()[self.trivia_range(index, piece).to_range()]);
            }
            out.extend_from_slice(&self.text.bytes()[self.token_range(index).to_range()]);
        }
        out
    }

    /// Indices of the trivia pieces before token `index`.
    pub(crate) fn leading_trivia(&self, index: usize) -> Range<usize> {
        let start = self.tokens[index].trivia as usize;
        let end = self.tokens.get(index + 1).map_or(self.trivia.len(), |next| next.trivia as usize);
        start..end
    }

    /// Text range of token `index`. It ends where the next token or its first trivia
    /// piece starts.
    pub(crate) fn token_range(&self, index: usize) -> TextRange {
        token_range(&self.tokens, &self.trivia, index, self.text.bytes())
    }

    /// Text range of trivia piece `piece`, which leads token `owner`.
    pub(crate) fn trivia_range(&self, owner: usize, piece: usize) -> TextRange {
        let start = self.trivia[piece].start;
        let end = if piece + 1 < self.leading_trivia(owner).end {
            self.trivia[piece + 1].start
        } else {
            self.tokens[owner].start
        };
        TextRange { start, end }
    }

    pub(crate) fn parent_of(&self, id: NodeId) -> Option<NodeId> {
        let parent = self.parents[id.index()];
        (parent != u32::MAX).then_some(NodeId(parent))
    }
}

/// The text of a tree: a string when it is valid UTF-8, as the files a check reads are,
/// so that the text of tokens and nodes can be had as strings without checking it again.
#[derive(Clone)]
pub(crate) enum Source {
    Str(Box<str>),
    Bytes(Box<[u8]>),
}

impl Source {
    pub(crate) fn new(text: &[u8]) -> Self {
        match std::str::from_utf8(text) {
            Ok(text) => Self::Str(text.into()),
            Err(_) => Self::Bytes(text.into()),
        }
    }

    #[inline]
    pub(crate) fn bytes(&self) -> &[u8] {
        match self {
            Self::Str(text) => text.as_bytes(),
            Self::Bytes(text) => text,
        }
    }
}

/// Trees are equal if they come from the same language and have equal arrays.
impl PartialEq for SyntaxTree {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.language, other.language)
            && self.text.bytes() == other.text.bytes()
            && self.tokens == other.tokens
            && self.trivia == other.trivia
            && self.nodes == other.nodes
            && self.parents == other.parents
            && self.errors == other.errors
    }
}

impl Eq for SyntaxTree {}

impl fmt::Debug for SyntaxTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyntaxTree")
            .field("language", &self.language.name)
            .field("bytes", &self.text.bytes().len())
            .field("tokens", &self.tokens.len())
            .field("trivia", &self.trivia.len())
            .field("nodes", &self.nodes.len())
            .field("errors", &self.errors.len())
            .finish_non_exhaustive()
    }
}

/// Text range of token `index`: up to the next token or its first trivia piece. Past the
/// last token, the empty range at the end of the text.
pub(crate) fn token_range(tokens: &[Token], trivia: &[Trivia], index: usize, text: &[u8]) -> TextRange {
    let Some(token) = tokens.get(index) else { return TextRange::empty(text_len(text)) };
    let end = match tokens.get(index + 1) {
        Some(next) => {
            let next_trivia_end = tokens.get(index + 2).map_or(trivia.len(), |t| t.trivia as usize);
            if (next.trivia as usize) < next_trivia_end {
                trivia[next.trivia as usize].start
            } else {
                next.start
            }
        }
        None => text_len(text),
    };
    TextRange { start: token.start, end }
}

/// Length of a source text as an offset. Every way of building a tree checks that offsets
/// fit in 32 bits, so this cannot truncate.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn text_len(text: &[u8]) -> u32 {
    text.len() as u32
}

/// An array index or offset as a 32-bit id.
///
/// # Panics
///
/// If it does not fit, which the limit on the text length prevents.
pub(crate) fn index_u32(index: usize) -> u32 {
    u32::try_from(index).expect("syntax trees are limited to 32-bit offsets and indices")
}
