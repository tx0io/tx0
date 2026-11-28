//! HTML lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. It reads HTML as the current HTML Living Standard describes it: void elements,
//! optional end tags, raw text elements such as `script` and `style`, and `svg` and `math`
//! inside HTML. Markup that browsers would repair stays in the tree as written, and end
//! tags that close nothing become ERROR nodes. Lexing and parsing take time linear in the
//! input, and nesting is limited, so no input can make them slow or exhaust the stack.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

pub use lexer::lex;
pub use parser::HTML_ELEMENTS;
use tx0_syntax::{Language, SyntaxTree};

use crate::kind::{DOCUMENT, ELEMENT, KIND_DESCRIPTIONS, KIND_NAMES};

pub static HTML: Language = Language {
    name: "html",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item: |kind, parent| parent == DOCUMENT && kind == ELEMENT,
};

/// Parses an HTML document or fragment.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8]) -> SyntaxTree {
    SyntaxTree::parse(&HTML, text, lex(text), DOCUMENT, parser::document)
}

/// Like [`parse`], and also returns the number of token lookups the parser made. Tests
/// use it to check that parsing takes linear time on any input.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8]) -> (SyntaxTree, u64) {
    SyntaxTree::parse_counting(&HTML, text, lex(text), DOCUMENT, parser::document)
}
