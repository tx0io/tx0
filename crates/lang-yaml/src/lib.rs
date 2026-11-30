//! YAML lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. It covers YAML 1.2 as configuration files use it: several documents per file,
//! block and flow collections, plain, quoted and block scalars, anchors, aliases, tags and
//! directives. Errors become ERROR nodes and are listed beside the tree. Lexing and parsing
//! take time linear in the input, and nesting is limited, so no input can exhaust the
//! stack.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

pub use lexer::{Lexing, lex};
use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::{DOCUMENT, KIND_DESCRIPTIONS, KIND_NAMES, YAML_FILE};

pub static YAML: Language = Language {
    name: "yaml",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item: |kind, parent| parent == YAML_FILE && (kind == DOCUMENT || kind == SyntaxKind::ERROR),
};

/// JSON, read with the YAML parser: JSON text is YAML 1.2 in flow style, so its trees have
/// the kinds of YAML. A file with comments or trailing commas, as some tools accept, parses
/// with errors.
pub static JSON: Language = Language {
    name: "json",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item: |kind, parent| parent == YAML_FILE && (kind == DOCUMENT || kind == SyntaxKind::ERROR),
};

/// Parses a JSON file as YAML, giving a tree of the language [`JSON`].
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_json(text: &[u8]) -> SyntaxTree {
    let Lexing { lexed, columns, lines } = lex(text);
    let grammar = parser::Grammar { columns: &columns, lines: &lines };
    SyntaxTree::parse_counting(&JSON, text, lexed, YAML_FILE, |p| grammar.file(p)).0
}

/// Parses a YAML file.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8]) -> SyntaxTree {
    parse_counting(text).0
}

/// Like [`parse`], and also returns the number of token lookups the parser made.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8]) -> (SyntaxTree, u64) {
    let Lexing { lexed, columns, lines } = lex(text);
    let grammar = parser::Grammar { columns: &columns, lines: &lines };
    SyntaxTree::parse_counting(&YAML, text, lexed, YAML_FILE, |p| grammar.file(p))
}
