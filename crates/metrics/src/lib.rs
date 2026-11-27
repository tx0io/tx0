//! Measures of source files: lines, complexity, functions, and token streams for finding
//! duplicated code.
//!
//! [`measure`] takes the syntax tree of a file and gives its [`FileMetrics`] and its
//! [`TokenStream`] in one pass. Both depend only on the content of the file and the parser,
//! so they are cached by the fingerprint of the content ([`cache`]), apart from each other:
//! reports of metrics read only the small part.
//!
//! # Definitions
//!
//! - **Lines** are the lines of the file, **code** the lines with at least one token and
//!   **comments** the lines with at least part of a comment. A line can be both.
//! - **Complexity** is one plus the number of decision points of a function: each branch,
//!   loop, `case` other than `default`, exception handler, conditional expression and short
//!   circuit operator. It counts the paths through the function, on its syntax.
//! - **Nesting** is a complexity that weighs each decision by how deep it sits: a decision
//!   counts one plus the number of branches, loops, cases, handlers, conditional expressions
//!   and nested anonymous functions around it within the function. An `else if` weighs as
//!   much as the `if` it continues, and a short circuit operator counts one wherever it is.
//!   Flat code scores close to its complexity; code that hides decisions inside decisions
//!   scores far above it.
//! - **Length** is the number of lines of code of a function, and **parameters** the
//!   number of parameters it declares.
//!
//! A function is a named function, method or constructor, or an anonymous function at the
//! top level or bound to a name (`const f = () => ...`). Other anonymous functions count
//! toward the function they are written in. The totals of a file add up its functions and
//! the decisions outside them.

pub mod cache;
pub mod clones;
mod encode;
mod measure;
mod spec;

pub use measure::{SEPARATOR, measure};

/// What is measured of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileMeasures {
    pub metrics: FileMetrics,
    pub tokens: TokenStream,
}

/// The metrics of a file and its functions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileMetrics {
    pub lines: u32,
    pub code: u32,
    pub comments: u32,
    pub complexity: u32,
    pub nesting: u32,
    /// In the order they start.
    pub functions: Vec<Function>,
}

/// The metrics of a function.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Function {
    /// The path of the function, such as `Server.handle`, as findings name symbols.
    pub name: String,
    /// The 1-based lines where it starts and ends.
    pub line: u32,
    pub end_line: u32,
    pub length: u32,
    pub params: u32,
    pub complexity: u32,
    pub nesting: u32,
}

/// The tokens of a file as numbers for comparing code: equal numbers for tokens that count
/// as equal. Whitespace and comments are left out, literals are equal to every literal of
/// their kind, and identifiers keep their names. Imports and similar declarations are
/// replaced by [`SEPARATOR`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TokenStream {
    pub hashes: Vec<u32>,
    /// The 1-based line where each token starts.
    pub lines: Vec<u32>,
}

/// Sums of metrics over files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub files: u64,
    pub lines: u64,
    pub code: u64,
    pub comments: u64,
    pub functions: u64,
    pub complexity: u64,
    pub nesting: u64,
    pub max_complexity: u32,
    pub max_nesting: u32,
    pub max_length: u32,
    pub max_params: u32,
}

impl Totals {
    pub fn add(&mut self, metrics: &FileMetrics) {
        self.files += 1;
        self.lines += u64::from(metrics.lines);
        self.code += u64::from(metrics.code);
        self.comments += u64::from(metrics.comments);
        self.functions += metrics.functions.len() as u64;
        self.complexity += u64::from(metrics.complexity);
        self.nesting += u64::from(metrics.nesting);
        for f in &metrics.functions {
            self.max_complexity = self.max_complexity.max(f.complexity);
            self.max_nesting = self.max_nesting.max(f.nesting);
            self.max_length = self.max_length.max(f.length);
            self.max_params = self.max_params.max(f.params);
        }
    }
}
