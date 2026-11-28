//! CSS, SCSS and Less lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. It reads CSS as CSS Syntax Level 3 describes it, with the at-rules and the
//! nesting of current CSS. SCSS and Less are dialects: their variables, comments,
//! interpolation, nested properties and mixin calls are read in their own modes, and
//! their control directives are at-rules like any other. Lexing and parsing take time
//! linear in the input, and nesting is limited, so no input can make them slow or exhaust
//! the stack.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

pub use lexer::lex;
use tx0_syntax::{Language, SyntaxTree};

use crate::kind::{AT_RULE, KIND_DESCRIPTIONS, KIND_NAMES, RULE, STYLESHEET};

/// The language of a stylesheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dialect(u8);

impl Dialect {
    pub const CSS: Self = Self(0);
    pub const SCSS: Self = Self(1);
    pub const LESS: Self = Self(2);

    #[must_use]
    pub fn language(self) -> &'static Language {
        match self.0 {
            1 => &SCSS,
            2 => &LESS,
            _ => &CSS,
        }
    }
}

fn is_item(kind: tx0_syntax::SyntaxKind, parent: tx0_syntax::SyntaxKind) -> bool {
    parent == STYLESHEET && (kind == RULE || kind == AT_RULE)
}

pub static CSS: Language = Language {
    name: "css",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item,
};

pub static SCSS: Language = Language {
    name: "scss",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item,
};

pub static LESS: Language = Language {
    name: "less",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item,
};

/// Parses a stylesheet.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8], dialect: Dialect) -> SyntaxTree {
    parse_counting(text, dialect).0
}

/// Like [`parse`], and also returns the number of token lookups the parser made. Tests
/// use it to check that parsing takes linear time on any input.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8], dialect: Dialect) -> (SyntaxTree, u64) {
    SyntaxTree::parse_counting(dialect.language(), text, lex(text, dialect), STYLESHEET, |p| {
        parser::stylesheet(p, dialect);
    })
}
