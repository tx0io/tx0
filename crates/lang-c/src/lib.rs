//! C lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. The grammar is that of C23 with the GNU extensions common in real code:
//! statement expressions, `__attribute__`, `asm` statements with `goto`, `typeof`,
//! `__extension__`, case ranges, labels as values and computed `goto`, ranges in
//! designated initializers, nested functions, `__int128`, `__label__` and the builtins that
//! take types, such as `__builtin_offsetof` and `__builtin_va_arg`. K&R definitions parse
//! as well.
//!
//! The tree is the file as written, without preprocessing: directives are nodes where
//! they stand, macros are not expanded, and of conditional branches that cannot all be
//! read one after the other, only the first is parsed, with the others kept as trivia. The
//! lexer's documentation describes which branches are read, and the parser's how macro
//! uses and the question of whether a name is a type are handled without knowing the
//! macros. The expanded view of a translation unit, as the compiler sees it, is a matter
//! for a later stage.
//!
//! Parsing keeps going after errors: unexpected tokens become ERROR nodes and errors are
//! listed beside the tree. Lexing and parsing take time linear in the input, and nesting
//! is limited, so no input can make them slow or exhaust the stack: the deepest nesting
//! allowed needs less than 1 MiB of stack in optimized builds, and less than the 2 MiB that
//! new threads get by default in unoptimized ones.
//!
//! Top-level declarations, function definitions and directives are items with
//! fingerprints of their own, so that an edit inside one function leaves the fingerprints
//! of the others unchanged.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::*;

pub static C: Language = Language {
    name: "c",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item,
};

/// Declarations, definitions and directives at the top level are items.
fn is_item(kind: SyntaxKind, parent: SyntaxKind) -> bool {
    parent == TRANSLATION_UNIT && kind != SyntaxKind::ERROR
}

/// Parses a C source or header file.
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
    let (tree, steps) = SyntaxTree::parse_counting(&C, text, lexed, TRANSLATION_UNIT, |p| {
        scanned = parser::translation_unit(p, text, &tokens);
    });
    tokens.recycle();
    (tree, steps + scanned)
}
