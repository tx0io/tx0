//! Java lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. The grammar is that of Java SE 25: records, sealed types, patterns in
//! `instanceof` and `switch`, switch expressions, text blocks, modules, unnamed variables,
//! compact source files with top-level methods, module imports and statements before
//! `super(...)`. The parser accepts the programs the Java compiler's parser accepts.
//!
//! Parsing keeps going after errors: unexpected tokens become ERROR nodes and errors are
//! listed beside the tree. Lexing and parsing take time linear in the input, and nesting
//! is limited, so no input can make them slow or exhaust the stack: the deepest nesting
//! allowed needs less than 1 MiB of stack in optimized builds, and less than the 2 MiB that
//! new threads get by default in unoptimized ones.
//!
//! Declarations at the top level and in the bodies of classes, interfaces, enums and
//! records are items with fingerprints of their own, so that an edit inside one method
//! leaves the fingerprints of the others unchanged.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::*;

pub static JAVA: Language = Language {
    name: "java",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item,
};

/// Declarations at the top level and in bodies of types are items.
fn is_item(kind: SyntaxKind, parent: SyntaxKind) -> bool {
    match parent {
        SOURCE_FILE => kind != SyntaxKind::ERROR,
        CLASS_BODY | ENUM_BODY => matches!(
            kind,
            CLASS_DECL
                | INTERFACE_DECL
                | ENUM_DECL
                | RECORD_DECL
                | ANNOTATION_TYPE_DECL
                | FIELD_DECL
                | METHOD_DECL
                | CONSTRUCTOR_DECL
                | COMPACT_CONSTRUCTOR_DECL
                | INITIALIZER
                | ENUM_CONSTANT
        ),
        _ => false,
    }
}

/// Parses a Java source file.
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
    let (tree, steps) = SyntaxTree::parse_counting(&JAVA, text, lexed, SOURCE_FILE, |p| {
        scanned = parser::source_file(p, text, &tokens);
    });
    tokens.recycle();
    (tree, steps + scanned)
}
