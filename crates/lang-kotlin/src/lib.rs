//! Kotlin lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. The grammar is that of Kotlin 2: classes, objects and companions, data, sealed,
//! value and enum classes, extension functions and properties, generics with variance and
//! `reified`, lambdas with trailing-lambda calls, string templates, `when` with guards,
//! `suspend` functions and types, annotations with use-site targets, nullable types with
//! safe calls and the elvis operator, property delegates, context parameters, and scripts
//! with statements at the top level as in `.kts` files. Statements end at line breaks as
//! the language specifies.
//!
//! Parsing keeps going after errors: unexpected tokens become ERROR nodes and errors are
//! listed beside the tree. Lexing and parsing take time linear in the input, and nesting
//! is limited, so no input can make them slow or exhaust the stack.
//!
//! Declarations at the top level and in class bodies are items with fingerprints of their
//! own, so that an edit inside one function leaves the fingerprints of the others
//! unchanged.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::*;

pub static KOTLIN: Language = Language {
    name: "kotlin",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item,
};

/// Declarations and statements at the top level, and declarations in class bodies, are
/// items.
fn is_item(kind: SyntaxKind, parent: SyntaxKind) -> bool {
    match parent {
        SOURCE_FILE => kind != SyntaxKind::ERROR,
        CLASS_BODY => matches!(
            kind,
            CLASS_DECL
                | OBJECT_DECL
                | FUN_DECL
                | PROPERTY_DECL
                | TYPEALIAS_DECL
                | INIT_BLOCK
                | SECONDARY_CONSTRUCTOR
                | ENUM_ENTRY
        ),
        _ => false,
    }
}

/// Parses a Kotlin source file or script.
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
    let (tree, steps) = SyntaxTree::parse_counting(&KOTLIN, text, lexed, SOURCE_FILE, |p| {
        scanned = parser::source_file(p, text, &tokens);
    });
    (tree, steps + scanned)
}
