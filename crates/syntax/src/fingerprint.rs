//! The syntax fingerprint: a hash of what a tree means, not how it is laid out.
//!
//! The hash covers the preorder stream of node kinds, token kinds, the texts of
//! identifiers and literals, and directive comments. Whitespace, plain comments and byte
//! offsets are left out, so reformatting a file keeps its fingerprint. Since the node and
//! token arrays depend only on what is hashed, equal fingerprints mean equal arrays, and
//! anything that refers to a node or token by index stays valid.
//!
//! Items are hashed separately, and a parent hashes the fingerprint of an item in place of
//! its contents (a Merkle tree). An edit inside one function therefore changes the
//! fingerprint of that function and of the file, and of nothing else.

use tx0_fingerprint::{Domain, Fingerprint, StableHasher};

use crate::{NodeId, SyntaxTree, TriviaClass, WalkEvent};

/// Domain of syntax fingerprints. Changing the encoding below requires a new version.
pub const SYNTAX_DOMAIN: &str = "tx0 syntax v1";

static SYNTAX: Domain = Domain::new(SYNTAX_DOMAIN);

const ENTER: u8 = 0;
const LEAVE: u8 = 1;
const TOKEN: u8 = 2;
const DIRECTIVE: u8 = 3;
const ITEM: u8 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxFingerprint {
    pub file: Fingerprint,
    /// Every item in preorder, with its fingerprint.
    pub items: Vec<(NodeId, Fingerprint)>,
}

impl SyntaxTree {
    #[must_use]
    pub fn fingerprint(&self) -> SyntaxFingerprint {
        let language = self.language;
        let new_hasher = || {
            let mut hasher = SYNTAX.hasher();
            hasher.write(language.name);
            hasher.write(&language.version);
            hasher
        };
        let mut file = new_hasher();
        let mut items = Vec::new();
        // Items being hashed, innermost last, with their node and their index in `items`.
        let mut open: Vec<(StableHasher, NodeId, usize)> = Vec::new();
        let mut kinds = Vec::new();
        for event in self.root().preorder() {
            match event {
                WalkEvent::Enter(node) => {
                    let kind = node.kind();
                    if let Some(&parent) = kinds.last()
                        && (language.is_item)(kind, parent)
                    {
                        open.push((new_hasher(), node.id(), items.len()));
                        items.push((node.id(), Fingerprint::from_bytes([0; 32])));
                    }
                    let hasher = open.last_mut().map_or(&mut file, |item| &mut item.0);
                    hasher.write(&ENTER);
                    hasher.write(&kind.raw());
                    kinds.push(kind);
                }
                WalkEvent::Token(token) => {
                    let hasher = open.last_mut().map_or(&mut file, |item| &mut item.0);
                    for piece in
                        token.leading_trivia().filter(|piece| piece.class() == TriviaClass::Directive)
                    {
                        hasher.write(&DIRECTIVE);
                        hasher.write(&piece.kind().raw());
                        write_bytes(hasher, piece.text());
                    }
                    hasher.write(&TOKEN);
                    hasher.write(&token.kind().raw());
                    if language.text_kinds.contains(token.kind()) {
                        write_bytes(hasher, token.text());
                    }
                }
                WalkEvent::Leave(node) => {
                    kinds.pop();
                    open.last_mut().map_or(&mut file, |item| &mut item.0).write(&LEAVE);
                    if let Some((hasher, _, index)) = open.pop_if(|(_, item, _)| *item == node.id()) {
                        let fingerprint = hasher.finish();
                        items[index].1 = fingerprint;
                        let parent = open.last_mut().map_or(&mut file, |item| &mut item.0);
                        parent.write(&ITEM);
                        parent.write(&fingerprint);
                    }
                }
            }
        }
        SyntaxFingerprint { file: file.finish(), items }
    }
}

fn write_bytes(hasher: &mut StableHasher, bytes: &[u8]) {
    hasher.write(&bytes.len());
    hasher.write_raw(bytes);
}
