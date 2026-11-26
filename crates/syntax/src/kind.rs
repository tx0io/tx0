use std::fmt;

use crate::TokenSet;

/// The kind of a token, trivia piece or node.
///
/// Kinds are numbers chosen by each language. Values below [`SyntaxKind::FIRST_LANGUAGE`]
/// are shared by all languages; a language numbers its own kinds from there on, usually
/// with [`kinds!`](crate::kinds), and names them in its [`Language`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SyntaxKind(u16);

impl SyntaxKind {
    /// A node holding tokens the parser could not fit into the grammar.
    pub const ERROR: Self = Self(0);
    /// A token made of bytes the lexer could not classify.
    pub const UNKNOWN: Self = Self(1);
    /// The last token of every file. It has no text; its leading trivia is the end of the file.
    pub const EOF: Self = Self(2);

    /// The first kind a language may define.
    pub const FIRST_LANGUAGE: u16 = 64;

    const SHARED_NAMES: [&'static str; 3] = ["ERROR", "UNKNOWN", "EOF"];
    const SHARED_DESCRIPTIONS: [&'static str; 3] = ["invalid syntax", "unknown character", "end of file"];

    #[must_use]
    pub const fn new(raw: u16) -> Self {
        Self(raw)
    }

    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }
}

impl fmt::Debug for SyntaxKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SyntaxKind({})", self.0)
    }
}

/// What the shared machinery needs to know about a language.
#[derive(Debug)]
pub struct Language {
    pub name: &'static str,
    /// Changes whenever the parser builds a different tree for some input, so that
    /// fingerprints of trees from different parser versions never collide.
    pub version: u32,
    /// Names of the kinds from [`SyntaxKind::FIRST_LANGUAGE`] on, as used in dumps.
    pub kind_names: &'static [&'static str],
    /// Descriptions of the same kinds for error messages, such as "`)`" or "identifier".
    pub kind_descriptions: &'static [&'static str],
    /// Token kinds whose text matters beyond their kind: identifiers and literals. Other
    /// tokens are fingerprinted by kind alone, which also makes an inserted semicolon equal
    /// to a written one.
    pub text_kinds: TokenSet,
    /// Whether a node of the first kind, inside a node of the second, is an item: a unit
    /// that gets its own fingerprint, such as a function or a type declaration.
    pub is_item: fn(SyntaxKind, SyntaxKind) -> bool,
}

impl Language {
    #[must_use]
    pub fn kind_name(&self, kind: SyntaxKind) -> &'static str {
        Self::lookup(kind, &SyntaxKind::SHARED_NAMES, self.kind_names)
    }

    #[must_use]
    pub fn describe(&self, kind: SyntaxKind) -> &'static str {
        Self::lookup(kind, &SyntaxKind::SHARED_DESCRIPTIONS, self.kind_descriptions)
    }

    fn lookup(kind: SyntaxKind, shared: &[&'static str], own: &[&'static str]) -> &'static str {
        let found = match kind.0.checked_sub(SyntaxKind::FIRST_LANGUAGE) {
            Some(index) => own.get(usize::from(index)),
            None => shared.get(usize::from(kind.0)),
        };
        found.copied().unwrap_or("?")
    }
}

/// Defines consecutive [`SyntaxKind`] constants from [`SyntaxKind::FIRST_LANGUAGE`] on,
/// with a description for each, and two arrays for [`Language`]: the names and the
/// descriptions, in the same order.
///
/// ```
/// tx0_syntax::kinds! {
///     names: NAMES, descriptions: DESCRIPTIONS;
///     IDENT: "identifier",
///     L_PAREN: "`(`",
///     CALL: "call",
/// }
/// assert_eq!(L_PAREN.raw(), tx0_syntax::SyntaxKind::FIRST_LANGUAGE + 1);
/// assert_eq!(NAMES[2], "CALL");
/// assert_eq!(DESCRIPTIONS[0], "identifier");
/// ```
#[macro_export]
macro_rules! kinds {
    (names: $names:ident, descriptions: $descriptions:ident; $($kind:ident: $description:literal),* $(,)?) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u16)]
        enum KindIndex { $($kind),* }

        $(
            pub const $kind: $crate::SyntaxKind =
                $crate::SyntaxKind::new($crate::SyntaxKind::FIRST_LANGUAGE + KindIndex::$kind as u16);
        )*

        pub static $names: &[&str] = &[$(stringify!($kind)),*];
        pub static $descriptions: &[&str] = &[$($description),*];
    };
}
