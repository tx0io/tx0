//! Lossless syntax trees shared by all language front ends.
//!
//! A language provides a lexer, which fills [`Lexed`] with tokens and trivia, and a
//! recursive descent grammar, which drives a [`Parser`]. This crate turns the result into a
//! [`SyntaxTree`]: flat arrays of tokens, trivia and nodes with 32-bit indices, built in one
//! pass and immutable afterwards.
//!
//! - **Lossless.** Tokens and trivia tile the input, so [`SyntaxTree::print`] gives back
//!   the exact bytes, for any input.
//! - **Total.** Every input gives a tree. Text the grammar cannot place goes into
//!   [`SyntaxKind::ERROR`] nodes, and errors are kept beside the tree.
//! - **Flat.** Nodes are stored in preorder. A node's children follow it, and skipping a
//!   subtree is one index. Trivia is not in the node array; each piece belongs to the
//!   significant token after it.
//! - **Fingerprinted.** [`SyntaxTree::fingerprint`] hashes what the code says, not how it
//!   is laid out, per item and per file.
//!
//! Navigation goes through the copyable handles [`SyntaxNode`] and [`SyntaxToken`].

mod build;
mod cursor;
mod dump;
mod fingerprint;
mod kind;
mod lexed;
pub mod names;
mod parser;
pub mod scan;
pub mod scratch;
pub mod shape;
mod token_set;
mod tree;
mod validate;

pub use cursor::{Children, Element, Elements, Preorder, SyntaxNode, SyntaxToken, TriviaPiece, WalkEvent};
pub use fingerprint::{SYNTAX_DOMAIN, SyntaxFingerprint};
pub use kind::{Language, SyntaxKind};
pub use lexed::{Lexed, MAX_TEXT_LEN};
pub use names::{FastMap, FastSet, NameId, Names, ScopeTable};
pub use parser::{CompletedMarker, Marker, Parser};
pub use token_set::TokenSet;
pub use tree::{Node, NodeId, SyntaxError, SyntaxTree, TextRange, Token, TokenId, Trivia, TriviaClass};
pub use validate::InvalidTree;
