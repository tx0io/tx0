//! XML lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. It reads XML 1.0 and 1.1 documents: the prolog with the XML declaration and
//! the document type declaration, elements, attributes, character data, CDATA sections,
//! comments and processing instructions. Mistakes against well-formedness are reported
//! beside the tree and recovered from, so a missing end tag damages one element and not
//! the rest of the file. Lexing and parsing take time linear in the input, and nesting is
//! limited, so no input can make them slow or exhaust the stack.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

pub use lexer::lex;
use tx0_syntax::{Language, SyntaxTree};

use crate::kind::{DOCUMENT, ELEMENT, KIND_DESCRIPTIONS, KIND_NAMES};

pub static XML: Language = Language {
    name: "xml",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item: |kind, parent| parent == ELEMENT && kind == ELEMENT,
};

/// Parses an XML document.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8]) -> SyntaxTree {
    SyntaxTree::parse(&XML, text, lex(text), DOCUMENT, parser::document)
}

/// Like [`parse`], and also returns the number of token lookups the parser made.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8]) -> (SyntaxTree, u64) {
    SyntaxTree::parse_counting(&XML, text, lex(text), DOCUMENT, parser::document)
}
