//! SQL lexer and parser producing lossless syntax trees, for several dialects.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. One grammar covers a common core and the dialects PostgreSQL, MySQL and
//! MariaDB, SQLite, T-SQL with its batches, variables and procedural statements, and
//! Oracle SQL with PL/SQL blocks, packages, cursors and exception handlers. The
//! [`Dialect`] decides where the dialects disagree; [`Dialect::detect`] finds it from the
//! extension of a file and from its content.
//!
//! Statements the grammar does not model in detail, such as most administrative commands,
//! become `GENERIC_STMT` nodes over their balanced tokens, so they never cost the
//! statements around them. Lexing and parsing take time linear in the input, and nesting
//! is limited, so no input can make them slow or exhaust the stack.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

mod dialect;
pub mod kind;
mod lexer;
mod parser;

pub use dialect::Dialect;
pub use lexer::lex;
use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::{KIND_DESCRIPTIONS, KIND_NAMES, SOURCE_FILE};

macro_rules! language {
    ($name:ident, $text:literal) => {
        pub static $name: Language = Language {
            name: $text,
            version: 1,
            kind_names: KIND_NAMES,
            kind_descriptions: KIND_DESCRIPTIONS,
            text_kinds: kind::TEXT_KINDS,
            is_item,
        };
    };
}

language!(ANSI, "sql-ansi");
// The language of files whose dialect is found from their content. Trees never carry it:
// each carries the language of the dialect it was parsed in.
language!(DETECTED, "sql");
language!(POSTGRES, "sql-postgresql");
language!(MYSQL, "sql-mysql");
language!(SQLITE, "sql-sqlite");
language!(TSQL, "sql-tsql");
language!(PLSQL, "sql-plsql");

/// Statements of a file are its items, and so are the subprograms of a package.
fn is_item(kind: SyntaxKind, parent: SyntaxKind) -> bool {
    (parent == SOURCE_FILE && kind != SyntaxKind::ERROR)
        || (parent == kind::DECLARE_SECTION && kind == kind::SUBPROGRAM)
}

/// Parses SQL text in a dialect.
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
    let lexed = lex(text, dialect);
    // The grammar reads the text of tokens ahead, for words that are keywords only in
    // some places, so it keeps their starts.
    let starts: Vec<u32> = lexed.tokens().iter().map(|t| t.start).collect();
    SyntaxTree::parse_counting(dialect.language(), text, lexed, SOURCE_FILE, |p| {
        parser::source_file(p, text, &starts, dialect);
    })
}

/// Parses a text whose dialect is not known, after finding it from the content.
#[must_use]
pub fn parse_detected(text: &[u8]) -> SyntaxTree {
    parse(text, Dialect::sniff(text))
}
