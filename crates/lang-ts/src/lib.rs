//! JavaScript and TypeScript lexer and parser producing lossless syntax trees.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly. One grammar covers ECMAScript 2025 and current TypeScript, JSX included; a
//! [`Dialect`], usually chosen by file extension, selects TypeScript, JSX and declaration
//! files. The parser accepts the programs the TypeScript compiler's parser accepts, also in
//! JavaScript files, where type annotations parse as they do in the compiler and are left
//! for later checks to reject.
//!
//! Parsing keeps going after errors: unexpected tokens become ERROR nodes and errors are
//! listed beside the tree. Lexing and parsing take time linear in the input, and nesting
//! is limited, so no input can make them slow or exhaust the stack: the deepest nesting
//! allowed needs less than 1 MiB of stack in optimized builds, and less than the 2 MiB that
//! new threads get by default in unoptimized ones.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

// Grammar code names many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;

use tx0_syntax::{Language, SyntaxKind, SyntaxTree};

use crate::kind::{KIND_DESCRIPTIONS, KIND_NAMES, SOURCE_FILE};

/// The variant of the language a file is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(clippy::struct_excessive_bools, reason = "independent switches of the grammar, each read on its own")]
pub struct Dialect {
    /// TypeScript rather than JavaScript. In TypeScript, `f<T>(x)` is a call with type
    /// arguments; in JavaScript, two comparisons.
    pub typescript: bool,
    /// JSX is enabled: `<` where an expression starts begins an element. Without JSX,
    /// TypeScript reads `<T>x` as a type assertion.
    pub jsx: bool,
    /// A declaration file, `.d.ts`, which holds declarations only. The grammar is that of
    /// TypeScript; the flag is for later stages.
    pub declaration: bool,
    /// JavaScript with Flow type annotations, for files with a `@flow` pragma (see
    /// [`flow_pragma`]). Flow writes most annotations as TypeScript does; what it writes
    /// otherwise is read too: bounds of type parameters as `<T: Bound>`, variance as `+x`
    /// and `-x`, function types without parentheses (`T => U`) and with parameters without
    /// names (`(string, number) => void`), exact objects `{| |}`, spreads and `...` in
    /// object types, type casts `(x: T)`, `opaque type` and `import typeof`. As in
    /// TypeScript, `f<T>(x)` is a call with type arguments.
    pub flow: bool,
}

impl Dialect {
    pub const JAVASCRIPT: Self = Self { typescript: false, jsx: true, declaration: false, flow: false };
    pub const TYPESCRIPT: Self = Self { typescript: true, jsx: false, declaration: false, flow: false };
    pub const TSX: Self = Self { typescript: true, jsx: true, declaration: false, flow: false };
    /// JavaScript with JSX and Flow annotations.
    pub const FLOW: Self = Self { typescript: false, jsx: true, declaration: false, flow: true };
    pub const DECLARATION: Self = Self { typescript: true, jsx: false, declaration: true, flow: false };

    /// The dialect of a file by the extension of its name: `.js`, `.mjs`, `.cjs` and `.jsx`
    /// are JavaScript with JSX, as in the TypeScript compiler; `.ts`, `.mts` and `.cts`
    /// TypeScript; `.tsx` TypeScript with JSX; and names ending in `.d.ts`, `.d.mts` or
    /// `.d.cts`, or with a `.d.` before an extension as in `styles.d.css.ts`, declaration
    /// files. Other names have no dialect.
    #[must_use]
    pub fn from_path(path: &str) -> Option<Self> {
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_ascii_lowercase();
        let (stem, extension) = name.rsplit_once('.')?;
        match extension {
            "js" | "mjs" | "cjs" | "jsx" => Some(Self::JAVASCRIPT),
            "tsx" => Some(Self::TSX),
            "ts" | "mts" | "cts" => {
                let declaration = stem.split('.').skip(1).any(|part| part == "d");
                Some(if declaration { Self::DECLARATION } else { Self::TYPESCRIPT })
            }
            _ => None,
        }
    }

    fn language(self) -> &'static Language {
        match (self.typescript, self.jsx) {
            (false, _) => &JAVASCRIPT,
            (true, false) => &TYPESCRIPT,
            (true, true) => &TSX,
        }
    }
}

/// Whether a JavaScript file says it is checked by Flow: `@flow` in a comment before its
/// first token, as in `// @flow` or in the `@flow` line of a license header, after an
/// optional `#!` line. `@flow strict` and `@flow weak` count; `@flowtype` and other words
/// that only start with it do not.
#[must_use]
pub fn flow_pragma(text: &[u8]) -> bool {
    let mut at = 0;
    if text.starts_with(b"#!") {
        at = text.iter().position(|&b| b == b'\n').unwrap_or(text.len());
    }
    // The leading comments are short; a file that starts with pages of them is cut off.
    let end = text.len().min(at + (16 << 10));
    while at < end {
        let rest = &text[at..end];
        let comment = if rest.starts_with(b"//") {
            rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len())
        } else if rest.starts_with(b"/*") {
            match rest.windows(2).position(|w| w == b"*/") {
                Some(close) => close + 2,
                None => rest.len(),
            }
        } else if rest[0].is_ascii_whitespace() {
            at += 1;
            continue;
        } else {
            return false;
        };
        let body = &rest[..comment];
        let found = body.windows(5).enumerate().any(|(i, w)| {
            w == b"@flow"
                && !body.get(i + 5).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
        });
        if found {
            return true;
        }
        at += comment;
    }
    false
}

/// Top-level statements and declarations are items.
fn is_item(kind: SyntaxKind, parent: SyntaxKind) -> bool {
    parent == SOURCE_FILE && kind != SyntaxKind::ERROR
}

/// JavaScript, with JSX. The three languages share their kinds; they are separate because
/// the same text can give different trees in each, and so must not share fingerprints.
pub static JAVASCRIPT: Language = language("javascript");

/// TypeScript without JSX, also for declaration files.
pub static TYPESCRIPT: Language = language("typescript");

/// TypeScript with JSX.
pub static TSX: Language = language("tsx");

/// The script blocks of Vue single-file components, read as JavaScript or TypeScript.
pub static VUE: Language = language("vue");

const fn language(name: &'static str) -> Language {
    Language {
        name,
        version: 1,
        kind_names: KIND_NAMES,
        kind_descriptions: KIND_DESCRIPTIONS,
        text_kinds: kind::TEXT_KINDS,
        is_item,
    }
}

/// Parses a JavaScript or TypeScript source file.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8], dialect: Dialect) -> SyntaxTree {
    parse_counting(text, dialect).0
}

/// Like [`parse`], and also returns the number of token lookups the parser made, over all
/// rounds of relexing. Tests use it to check that parsing takes linear time on any input.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8], dialect: Dialect) -> (SyntaxTree, u64) {
    let mut relex = Vec::new();
    let mut total = 0;
    loop {
        let (lexed, tokens) = lexer::lex(text, dialect, &relex);
        let mut outcome = (None, 0);
        let (tree, steps) = SyntaxTree::parse_counting(dialect.language(), text, lexed, SOURCE_FILE, |p| {
            outcome = parser::source_file(p, &tokens, dialect, relex.len());
        });
        tokens.recycle();
        let (correction, speculation_steps) = outcome;
        total += steps + speculation_steps;
        match correction {
            Some(correction) => relex.push(correction),
            None => return (tree, total),
        }
    }
}
