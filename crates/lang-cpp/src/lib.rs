//! C++ lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. The grammar is that of C++23 with the GNU extensions common in real code:
//! templates with their `<` and `>`, namespaces, classes with access specifiers, base
//! classes, constructors with member initializers, operator, conversion and destructor
//! names, lambdas, structured bindings, concepts and requires clauses and expressions,
//! modules, attributes, raw strings and user-defined literals, using declarations and
//! aliases, range `for`, `try` and `catch`, and the coroutine keywords, together with what
//! C++ shares with C.
//!
//! The tree is the file as written, without preprocessing, as for C: directives are nodes
//! where they stand, macros are not expanded, and of conditional branches that cannot all
//! be read one after the other, only the first is parsed, with the others kept as trivia.
//! Since headers are not read, the parser does not know what most names are; how it
//! decides between types and values, between template arguments and comparisons, and
//! between declarations and expressions is documented in the parser's module, together
//! with the table of names the file itself declares, which it consults first.
//!
//! Parsing keeps going after errors: unexpected tokens become ERROR nodes and errors are
//! listed beside the tree. Lexing and parsing take time linear in the input, and nesting
//! is limited, so no input can make them slow or exhaust the stack.
//!
//! Top-level declarations, function definitions and directives are items with
//! fingerprints of their own, and so are the declarations in the bodies of namespaces,
//! linkage specifications and exports, so that an edit inside one function leaves the
//! fingerprints of the others unchanged.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;
mod sniff;

pub use sniff::written_in_cpp;

use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::*;

pub static CPP: Language = Language {
    name: "cpp",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item,
};

/// Declarations, definitions and directives at the top level and in the bodies of
/// namespaces, linkage specifications and exports are items.
fn is_item(kind: SyntaxKind, parent: SyntaxKind) -> bool {
    (parent == TRANSLATION_UNIT || parent == DECLARATION_LIST) && kind != SyntaxKind::ERROR
}

/// Parses a C++ source or header file.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8]) -> SyntaxTree {
    parse_counting(text).0
}

/// Like [`parse`], and also returns the number of token lookups the parser made, those of
/// its scans ahead included. Tests use it to check that parsing takes linear time on any
/// input.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8]) -> (SyntaxTree, u64) {
    let (lexed, tokens) = lexer::lex(text);
    let mut scanned = 0;
    let (tree, steps) = SyntaxTree::parse_counting(&CPP, text, lexed, TRANSLATION_UNIT, |p| {
        scanned = parser::translation_unit(p, text, &tokens);
    });
    (tree, steps + scanned)
}
