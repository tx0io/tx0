//! Rust lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. The grammar is that of Rust 2024 as the compiler parses it before expanding
//! macros: items, generics with where clauses, lifetimes, traits and implementations,
//! closures, `async` and `.await`, patterns, `let`-`else` and `let` chains, labeled
//! blocks, raw strings and identifiers, and const generics. Macro definitions and the
//! input of macro invocations are kept as token trees, except for standard macros that
//! take expressions, such as `vec!`, `format!` and `assert_eq!`, whose input is parsed.
//!
//! Parsing keeps going after errors: unexpected tokens become ERROR nodes and errors are
//! listed beside the tree. Lexing and parsing take time linear in the input, and nesting
//! is limited, so no input can make them slow or exhaust the stack.
//!
//! Items at the top level, in modules, and in traits and implementations have fingerprints
//! of their own, so that an edit inside one function leaves the fingerprints of the others
//! unchanged.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

pub use lexer::lex;
use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::*;

pub static RUST: Language = Language {
    name: "rust",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item,
};

/// Items at the top level, in inline modules, and in traits, implementations and extern
/// blocks are items.
fn is_item(kind: SyntaxKind, parent: SyntaxKind) -> bool {
    match parent {
        SOURCE_FILE | ITEM_LIST | ASSOC_ITEM_LIST => kind != INNER_ATTR,
        _ => false,
    }
}

/// Parses a Rust source file.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8]) -> SyntaxTree {
    parse_counting(text).0
}

/// Like [`parse`], and also returns the number of token lookups the parser made. Tests
/// use it to check that parsing takes linear time on any input.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8]) -> (SyntaxTree, u64) {
    let (lexed, tokens) = lexer::lex_with_tokens(text);
    SyntaxTree::parse_counting(&RUST, text, lexed, SOURCE_FILE, |p| {
        parser::source_file(p, text, &tokens);
    })
}
