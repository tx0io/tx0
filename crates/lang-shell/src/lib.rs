//! Shell script lexer and parser producing lossless syntax trees, and the split of command
//! text into simple commands.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly: the simple commands of a script with the operators between them, its comments,
//! here-documents and `case` patterns. It covers the POSIX shell command language and the
//! common additions of bash. Lexing and parsing take time linear in the input, and nothing
//! nests in the tree, so no input can exhaust the stack.
//!
//! [`split`] reads shell text that is not a file of its own, such as the commands of a
//! Dockerfile's RUN instruction, as a list of simple commands.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;
pub mod split;

pub use lexer::lex;
use tx0_syntax::{Language, SyntaxTree};

use crate::kind::{KIND_DESCRIPTIONS, KIND_NAMES, SCRIPT};

pub static SHELL: Language = Language {
    name: "shell",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item: |kind, parent| parent == SCRIPT && kind == kind::COMMAND,
};

/// Parses a shell script.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8]) -> SyntaxTree {
    SyntaxTree::parse(&SHELL, text, lex(text), SCRIPT, parser::script)
}

/// Like [`parse`], and also returns the number of token lookups the parser made.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8]) -> (SyntaxTree, u64) {
    SyntaxTree::parse_counting(&SHELL, text, lex(text), SCRIPT, parser::script)
}
