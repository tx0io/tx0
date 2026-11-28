//! Dockerfile lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. It covers the instructions of the current Dockerfile reference with the
//! additions of `BuildKit`: parser directives, the escape directive, flags such as `--mount`, exec and
//! shell forms, and here-documents. Errors become ERROR nodes beside the instructions that
//! parse. Lexing and parsing take time linear in the input; instructions do not nest
//! beyond `ONBUILD`, so no input can exhaust the stack.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

pub use lexer::lex;
use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::{DOCKERFILE, KIND_DESCRIPTIONS, KIND_NAMES};

pub static DOCKERFILE_LANGUAGE: Language = Language {
    name: "dockerfile",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item: |kind, parent| parent == DOCKERFILE && kind != SyntaxKind::ERROR,
};

/// Parses a Dockerfile.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8]) -> SyntaxTree {
    SyntaxTree::parse(&DOCKERFILE_LANGUAGE, text, lex(text), DOCKERFILE, parser::dockerfile)
}

/// Like [`parse`], and also returns the number of token lookups the parser made.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8]) -> (SyntaxTree, u64) {
    SyntaxTree::parse_counting(&DOCKERFILE_LANGUAGE, text, lex(text), DOCKERFILE, parser::dockerfile)
}
