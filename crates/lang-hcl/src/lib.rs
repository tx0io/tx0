//! HCL lexer and parser producing lossless syntax trees, in the dialect Terraform writes.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. It covers the HCL native syntax: bodies of attributes and blocks with labels,
//! and expressions with templates, heredocs, function calls, tuples, objects, for
//! expressions, splats, and conditional, binary and unary operators. Errors become ERROR
//! nodes and are listed beside the tree. Lexing and parsing take time linear in the input,
//! and nesting is limited, so no input can exhaust the stack.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

pub use lexer::lex;
use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::{CONFIG_FILE, KIND_DESCRIPTIONS, KIND_NAMES};

pub static HCL: Language = Language {
    name: "hcl",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item: |kind, parent| parent == CONFIG_FILE && kind != SyntaxKind::ERROR,
};

/// Parses an HCL file.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8]) -> SyntaxTree {
    SyntaxTree::parse(&HCL, text, lex(text), CONFIG_FILE, parser::config_file)
}

/// Like [`parse`], and also returns the number of token lookups the parser made.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8]) -> (SyntaxTree, u64) {
    SyntaxTree::parse_counting(&HCL, text, lex(text), CONFIG_FILE, parser::config_file)
}
