//! PHP lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. The grammar is that of PHP 8.5 and the versions before it: files that mix
//! HTML and code, namespaces, classes, interfaces, traits and enums, attributes, typed
//! and readonly properties, constructor promotion, `match`, named arguments, arrow
//! functions and first-class callables, heredocs and nowdocs with interpolation, the
//! alternative syntax of control structures (`if: ... endif;`), and from the latest
//! versions property hooks, asymmetric visibility and the pipe operator. Inline HTML is
//! kept as tokens, so templates parse as the statements PHP runs.
//!
//! Parsing keeps going after errors: unexpected tokens become ERROR nodes and errors are
//! listed beside the tree. Lexing and parsing take time linear in the input, and nesting
//! is limited, so no input can make them slow or exhaust the stack.
//!
//! Declarations at the top level, in braced namespaces and in the bodies of classes,
//! interfaces, traits and enums are items with fingerprints of their own, so that an edit
//! inside one method leaves the fingerprints of the others unchanged.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::*;

pub static PHP: Language = Language {
    name: "php",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item,
};

/// Statements at the top level and in braced namespaces, and members of types, are items.
fn is_item(kind: SyntaxKind, parent: SyntaxKind) -> bool {
    match parent {
        SOURCE_FILE | NAMESPACE_BODY => kind != SyntaxKind::ERROR,
        CLASS_BODY => matches!(kind, METHOD_DECL | PROPERTY_DECL | CONST_DECL | ENUM_CASE | TRAIT_USE),
        _ => false,
    }
}

/// Parses a PHP file.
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
    let (lexed, tokens) = lexer::lex(text);
    SyntaxTree::parse_counting(&PHP, text, lexed, SOURCE_FILE, |p| parser::source_file(p, &tokens))
}
