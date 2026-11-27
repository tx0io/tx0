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

/// The punctuator at the start of `text`, if any: its length and kind, the longest that
/// fits. `::` counts only when `c23` is set, and digraphs only when `digraphs` is.
pub(crate) fn punctuator(text: &[u8], c23: bool, digraphs: bool) -> Option<(usize, Kind)> {
    #[allow(clippy::enum_glob_use, reason = "a table of all punctuators")]
    use Kind::*;
    let at = |i: usize| text.get(i).copied().unwrap_or(0);
    let (b1, b2) = (at(1), at(2));
    Some(match at(0) {
        b'[' => (1, LBracket),
        b']' => (1, RBracket),
        b'(' => (1, LParen),
        b')' => (1, RParen),
        b'{' => (1, LBrace),
        b'}' => (1, RBrace),
        b'~' => (1, Tilde),
        b'?' => (1, Question),
        b';' => (1, Semi),
        b',' => (1, Comma),
        b'.' if b1 == b'.' && b2 == b'.' => (3, Ellipsis),
        b'.' => (1, Dot),
        b'-' => match b1 {
            b'>' => (2, Arrow),
            b'-' => (2, MinusMinus),
            b'=' => (2, MinusEq),
            _ => (1, Minus),
        },
        b'+' => match b1 {
            b'+' => (2, PlusPlus),
            b'=' => (2, PlusEq),
            _ => (1, Plus),
        },
        b'&' => match b1 {
            b'&' => (2, AmpAmp),
            b'=' => (2, AmpEq),
            _ => (1, Amp),
        },
        b'|' => match b1 {
            b'|' => (2, PipePipe),
            b'=' => (2, PipeEq),
            _ => (1, Pipe),
        },
        b'*' if b1 == b'=' => (2, StarEq),
        b'*' => (1, Star),
        b'!' if b1 == b'=' => (2, Ne),
        b'!' => (1, Bang),
        b'/' if b1 == b'=' => (2, SlashEq),
        b'/' => (1, Slash),
        b'=' if b1 == b'=' => (2, EqEq),
        b'=' => (1, Eq),
        b'^' if b1 == b'=' => (2, CaretEq),
        b'^' => (1, Caret),
        b'#' if b1 == b'#' => (2, HashHash),
        b'#' => (1, Hash),
        b'%' => match b1 {
            b'=' => (2, PercentEq),
            b'>' if digraphs => (2, RBrace),
            b':' if digraphs && b2 == b'%' && at(3) == b':' => (4, HashHash),
            b':' if digraphs => (2, Hash),
            _ => (1, Percent),
        },
        b'<' => match b1 {
            b'<' if b2 == b'=' => (3, ShlEq),
            b'<' => (2, Shl),
            b'=' => (2, Le),
            b':' if digraphs => (2, LBracket),
            b'%' if digraphs => (2, LBrace),
            _ => (1, Lt),
        },
        b'>' => match b1 {
            b'>' if b2 == b'=' => (3, ShrEq),
            b'>' => (2, Shr),
            b'=' => (2, Ge),
            _ => (1, Gt),
        },
        b':' => match b1 {
            b':' if c23 => (2, ColonColon),
            b'>' if digraphs => (2, RBracket),
            _ => (1, Colon),
        },
        _ => return None,
    })
}
