//! Python lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. It covers the grammar of Python 3.14, which includes everything older
//! versions of Python 3 accept: f-strings as in PEP 701, t-strings, match statements,
//! type parameters, `except*` and parenthesized context managers. Errors are reported
//! where `CPython`'s parser reports them, and the parser keeps going: unexpected tokens
//! become ERROR nodes, errors are listed beside the tree, and an error stays within its
//! statement. Lexing and parsing take time linear in the input, and nesting is limited,
//! so no input can make them slow or exhaust the stack.
//!
//! Top-level statements are items, and so is every function and class definition, so a
//! fingerprint changes only for the definitions an edit is in.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

pub use lexer::lex;
use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::{CLASS_DEF, FUNCTION_DEF, KIND_DESCRIPTIONS, KIND_NAMES, MODULE};

pub static PYTHON: Language = Language {
    name: "python",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item: |kind, parent| {
        parent == MODULE && kind != SyntaxKind::ERROR || kind == FUNCTION_DEF || kind == CLASS_DEF
    },
};

/// Parses a Python source file.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8]) -> SyntaxTree {
    SyntaxTree::parse(&PYTHON, text, lex(text), MODULE, parser::module)
}

/// Like [`parse`], and also returns the number of token lookups the parser made. Tests
/// use it to check that parsing takes linear time on any input.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8]) -> (SyntaxTree, u64) {
    SyntaxTree::parse_counting(&PYTHON, text, lex(text), MODULE, parser::module)
}
