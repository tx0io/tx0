//! Regular expressions of the backtracking engines.
//!
//! [`parse`] reads a pattern into one syntax tree for the dialects of `java.util.regex`,
//! JavaScript, Python's `re`, .NET and PCRE (PHP's `preg_*`). The tree and the descent are
//! those of `java.util.regex`; a [`Dialect`] switches the places where the others differ:
//! named groups (`(?P<n>...)`, `(?'n'...)`), comments, which escapes exist, whether a `{`
//! that starts no repetition is a literal, and whether a quantifier may follow another one.
//! Constructs this crate does not model, such as conditionals and recursion, are a
//! [`Problem`], so that no analysis reads a pattern it does not understand.
//!
//! [`redos`] finds patterns whose matching takes exponential or polynomial time on inputs
//! that almost match, with an input that shows it.

#![allow(clippy::many_single_char_names, clippy::similar_names)]

mod parse;
pub mod redos;
mod set;
mod tree;
mod vm;

pub use parse::parse;
pub use tree::{Group, Item, Mode, Node, Problem, consumes, items, matches_char, nullable, walk};

/// The syntax a pattern is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    /// `java.util.regex.Pattern`.
    Java,
    /// JavaScript `RegExp`; `unicode` for the `u` and `v` flags.
    JavaScript { unicode: bool },
    /// Python's `re`.
    Python,
    /// .NET `System.Text.RegularExpressions`.
    DotNet,
    /// PCRE2, as PHP's `preg_*` functions use it, without the delimiters.
    Pcre,
}
