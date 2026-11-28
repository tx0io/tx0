//! C# lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. The grammar is that of C# 12 and the parts of later versions seen in released
//! code: file-scoped namespaces, records and primary constructors, top-level statements,
//! generics with constraints, properties, indexers and events, `async` and `await`, query
//! expressions, lambdas with modifiers and return types, patterns with their property,
//! list and relational forms, switch expressions, nullable annotations, collection
//! expressions, raw and interpolated strings, and unsafe code with pointers and function
//! pointers. Preprocessor directives are trivia, and of each `#if` group one branch is
//! read; see [`kind`] for which.
//!
//! Parsing keeps going after errors: unexpected tokens become ERROR nodes and errors are
//! listed beside the tree. Lexing and parsing take time linear in the input, and nesting
//! is limited, so no input can make them slow or exhaust the stack.
//!
//! Declarations at the top level, in namespaces and in the bodies of types, and top-level
//! statements, are items with fingerprints of their own, so that an edit inside one method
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

pub static CSHARP: Language = Language {
    name: "csharp",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item,
};

/// Declarations in compilation units, namespaces and types, enum members and top-level
/// statements are items.
fn is_item(kind: SyntaxKind, parent: SyntaxKind) -> bool {
    match parent {
        COMPILATION_UNIT | NAMESPACE_BODY | FILE_SCOPED_NAMESPACE_DECL | TYPE_BODY => matches!(
            kind,
            CLASS_DECL
                | STRUCT_DECL
                | INTERFACE_DECL
                | RECORD_DECL
                | ENUM_DECL
                | DELEGATE_DECL
                | EXTENSION_DECL
                | FIELD_DECL
                | EVENT_FIELD_DECL
                | METHOD_DECL
                | CONSTRUCTOR_DECL
                | DESTRUCTOR_DECL
                | OPERATOR_DECL
                | CONVERSION_DECL
                | PROPERTY_DECL
                | INDEXER_DECL
                | EVENT_DECL
                | GLOBAL_STMT
                | NAMESPACE_DECL
                | FILE_SCOPED_NAMESPACE_DECL
                | USING_DIRECTIVE
                | EXTERN_ALIAS
                | ATTRIBUTE_LIST
        ),
        ENUM_BODY => kind == ENUM_MEMBER,
        _ => false,
    }
}

/// Parses a C# source file.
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
    let (tree, steps) = SyntaxTree::parse_counting(&CSHARP, text, lexed, COMPILATION_UNIT, |p| {
        scanned = parser::compilation_unit(p, text, &tokens);
    });
    (tree, steps + scanned)
}
