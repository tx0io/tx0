//! Go lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. It covers the current Go specification, generics included, and keeps going
//! after errors: unexpected tokens become ERROR nodes and errors are listed beside the
//! tree. Lexing and parsing take time linear in the input, and nesting is limited, so no
//! input can make them slow or exhaust the stack: the deepest nesting allowed needs less
//! than 1 MiB of stack, even in unoptimized builds.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

pub use lexer::lex;
use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::{KIND_DESCRIPTIONS, KIND_NAMES, SOURCE_FILE};

pub static GO: Language = Language {
    name: "go",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item: |kind, parent| parent == SOURCE_FILE && kind != SyntaxKind::ERROR,
};

/// Parses a Go source file.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8]) -> SyntaxTree {
    SyntaxTree::parse(&GO, text, lex(text), SOURCE_FILE, parser::source_file)
}

/// Like [`parse`], and also returns the number of token lookups the parser made. Tests
/// use it to check that parsing takes linear time on any input.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8]) -> (SyntaxTree, u64) {
    SyntaxTree::parse_counting(&GO, text, lex(text), SOURCE_FILE, parser::source_file)
}
