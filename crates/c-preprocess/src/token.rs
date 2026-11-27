//! Preprocessing tokens.

use crate::intern::Sym;

/// The kind of a preprocessing token. Punctuators have a kind each; digraphs have the kind
/// of the punctuator they stand for and keep their own spelling.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Kind {
    Ident,
    /// A preprocessing number, which includes integer and floating constants.
    Number,
    /// A character constant, with its prefix.
    Char,
    /// A string literal, with its prefix.
    String,
    /// `<...>` after `#include` and the like.
    HeaderName,
    /// A byte that starts no other token, or an unterminated literal.
    Other,
    LBracket,
    RBracket,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Dot,
    Arrow,
    PlusPlus,
    MinusMinus,
    Amp,
    Star,
    Plus,
    Minus,
    Tilde,
    Bang,
    Slash,
    Percent,
    Shl,
    Shr,
    Lt,
    Gt,
    Le,
    Ge,
    EqEq,
    Ne,
    Caret,
    Pipe,
    AmpAmp,
    PipePipe,
    Question,
    Colon,
    ColonColon,
    Semi,
    Ellipsis,
    Eq,
    StarEq,
    SlashEq,
    PercentEq,
    PlusEq,
    MinusEq,
    ShlEq,
    ShrEq,
    AmpEq,
    CaretEq,
    PipeEq,
    Comma,
    Hash,
    HashHash,
    /// The end of a file or of a token list being expanded on its own. Never in an output.
    Eof,
    /// An empty operand of `##`. Never in an output.
    Placemarker,
}

/// Flag of a token: whitespace precedes it.
pub const SPACE: u8 = 1;
/// Flag of a token: it is the first on its line.
pub const LINE_START: u8 = 2;
/// Flag of an output token: it belongs to a directive kept in the output, `#pragma` or
/// `#ident`, which takes a line of its own.
pub const DIRECTIVE: u8 = 4;

/// Where a token comes from. See [`ExpansionMap`](crate::ExpansionMap) for how to resolve
/// one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Loc(pub(crate) u32);

/// A position, index or count that the crate keeps below 2^32: file texts are limited to
/// the location space, and so are the tokens, macro locations and scratch text of a unit.
#[allow(clippy::cast_possible_truncation)]
#[inline]
pub(crate) const fn small(n: usize) -> u32 {
    n as u32
}

/// Locations below this are byte positions in the files of a session.
pub(crate) const ENTRY_BASE: u32 = 0x8000_0000;
/// Locations from this on are positions in the text made by `#` and `##` in a unit.
pub(crate) const SCRATCH_BASE: u32 = 0xC000_0000;

impl Loc {
    pub(crate) const fn is_file(self) -> bool {
        self.0 < ENTRY_BASE
    }

    pub(crate) const fn is_scratch(self) -> bool {
        self.0 >= SCRATCH_BASE
    }

    pub(crate) const fn entry(index: usize) -> Self {
        Self(ENTRY_BASE + small(index))
    }

    pub(crate) const fn entry_index(self) -> usize {
        (self.0 - ENTRY_BASE) as usize
    }

    pub(crate) const fn scratch(offset: usize) -> Self {
        Self(SCRATCH_BASE + small(offset))
    }

    pub(crate) const fn scratch_offset(self) -> usize {
        (self.0 - SCRATCH_BASE) as usize
    }
}

/// A preprocessing token.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Token {
    pub sym: Sym,
    pub loc: Loc,
    /// The hide set, during expansion. Zero in outputs.
    pub(crate) hide: u32,
    pub kind: Kind,
    /// [`SPACE`], [`LINE_START`] and [`DIRECTIVE`].
    pub flags: u8,
    /// Length of the spelling in the file, with line splices; `u16::MAX` for long tokens.
    pub(crate) len: u16,
}

impl Token {
    pub(crate) fn new(kind: Kind, sym: Sym, loc: Loc, flags: u8) -> Self {
        Self { sym, loc, hide: 0, kind, flags, len: 0 }
    }

    pub(crate) fn eof(loc: Loc) -> Self {
        Self::new(Kind::Eof, crate::intern::sym::EMPTY, loc, LINE_START)
    }

    pub(crate) fn is_ident(&self, sym: Sym) -> bool {
        self.kind == Kind::Ident && self.sym == sym
    }
}

/// Punctuators by spelling, longest first within each starting byte, digraphs included.
pub(crate) const PUNCTUATORS: &[(&str, Kind)] = &[
    ("%:%:", Kind::HashHash),
    ("...", Kind::Ellipsis),
    ("<<=", Kind::ShlEq),
    (">>=", Kind::ShrEq),
    ("->", Kind::Arrow),
    ("++", Kind::PlusPlus),
    ("--", Kind::MinusMinus),
    ("<<", Kind::Shl),
    (">>", Kind::Shr),
    ("<=", Kind::Le),
    (">=", Kind::Ge),
    ("==", Kind::EqEq),
    ("!=", Kind::Ne),
    ("&&", Kind::AmpAmp),
    ("||", Kind::PipePipe),
    ("::", Kind::ColonColon),
    ("*=", Kind::StarEq),
    ("/=", Kind::SlashEq),
    ("%=", Kind::PercentEq),
    ("+=", Kind::PlusEq),
    ("-=", Kind::MinusEq),
    ("&=", Kind::AmpEq),
    ("^=", Kind::CaretEq),
    ("|=", Kind::PipeEq),
    ("##", Kind::HashHash),
    ("<:", Kind::LBracket),
    (":>", Kind::RBracket),
    ("<%", Kind::LBrace),
    ("%>", Kind::RBrace),
    ("%:", Kind::Hash),
    ("[", Kind::LBracket),
    ("]", Kind::RBracket),
    ("(", Kind::LParen),
    (")", Kind::RParen),
    ("{", Kind::LBrace),
    ("}", Kind::RBrace),
    (".", Kind::Dot),
    ("&", Kind::Amp),
    ("*", Kind::Star),
    ("+", Kind::Plus),
    ("-", Kind::Minus),
    ("~", Kind::Tilde),
    ("!", Kind::Bang),
    ("/", Kind::Slash),
    ("%", Kind::Percent),
    ("<", Kind::Lt),
    (">", Kind::Gt),
    ("^", Kind::Caret),
    ("|", Kind::Pipe),
    ("?", Kind::Question),
    (":", Kind::Colon),
    (";", Kind::Semi),
    ("=", Kind::Eq),
    (",", Kind::Comma),
    ("#", Kind::Hash),
];

/// The punctuator at the start of `text`, if any: its length and kind. `::` counts only
/// when `c23` is set, and digraphs only when `digraphs` is.
pub(crate) fn punctuator(text: &[u8], c23: bool, digraphs: bool) -> Option<(usize, Kind)> {
    let first = *text.first()?;
    for &(spelling, kind) in PUNCTUATORS {
        let s = spelling.as_bytes();
        if s[0] == first && text.starts_with(s) {
            if kind == Kind::ColonColon && !c23
                || !digraphs && matches!(s, b"<:" | b":>" | b"<%" | b"%>" | b"%:" | b"%:%:")
            {
                continue;
            }
            return Some((s.len(), kind));
        }
    }
    None
}
