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
    /// Where macro replacement decides the spacing of the token that follows, which its
    /// flags hold as a [`Run`]. Never in an output.
    Padding,
}

/// Flag of a token: whitespace precedes it.
pub const SPACE: u8 = 1;
/// Flag of a token: it is the first on its line.
pub const LINE_START: u8 = 2;
/// Flag of an output token: it belongs to a directive kept in the output, `#pragma` or
/// `#ident`, which takes a line of its own.
pub const DIRECTIVE: u8 = 4;

/// The bits of a token's flags that hold its [`Run`].
pub(crate) const RUN: u8 = 0b0111_1000;

/// The spacing state while padding is read before a token, in GCC's model of spacing:
/// nothing decided yet, so the token's own whitespace counts; no space; or a space.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Spacing {
    Open,
    Tight,
    Spaced,
}

/// The padding before a token: where macro replacement decides whether a space comes
/// before it, which is what `#` writes and what output shows. GCC puts a padding mark
/// before each expansion, whose source is the macro's name, one before each argument put
/// in place of a parameter, whose source is the parameter, and one without a source after
/// each. Read in order before a token, the first mark with a source decides by the
/// source's own whitespace; a mark without a source after one whose source had none opens
/// the decision again; and once a space is decided, it stays. A run of marks is a
/// function of the state it starts in, kept as its results for [`Spacing::Open`] and
/// [`Spacing::Tight`], since a space stays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Run {
    open: Spacing,
    tight: Spacing,
}

impl Run {
    /// No padding.
    pub(crate) const NONE: Self = Self { open: Spacing::Open, tight: Spacing::Tight };
    /// A mark without a source.
    pub(crate) const END: Self = Self { open: Spacing::Open, tight: Spacing::Open };

    /// A mark whose source has whitespace before it, or not.
    pub(crate) const fn mark(space: bool) -> Self {
        if space {
            Self { open: Spacing::Spaced, tight: Spacing::Tight }
        } else {
            Self { open: Spacing::Tight, tight: Spacing::Tight }
        }
    }

    const fn apply(self, state: Spacing) -> Spacing {
        match state {
            Spacing::Open => self.open,
            Spacing::Tight => self.tight,
            Spacing::Spaced => Spacing::Spaced,
        }
    }

    /// This run followed by `next`.
    pub(crate) const fn then(self, next: Self) -> Self {
        Self { open: next.apply(self.open), tight: next.apply(self.tight) }
    }

    /// Whether a token with this run before it has a space before it, given its own
    /// whitespace.
    pub(crate) const fn space(self, own: bool) -> bool {
        match self.open {
            Spacing::Open => own,
            Spacing::Tight => false,
            Spacing::Spaced => true,
        }
    }

    const fn code(state: Spacing) -> u8 {
        match state {
            Spacing::Open => 0,
            Spacing::Tight => 1,
            Spacing::Spaced => 2,
        }
    }

    const fn state(code: u8) -> Spacing {
        match code {
            0 => Spacing::Open,
            1 => Spacing::Tight,
            _ => Spacing::Spaced,
        }
    }

    /// The run of a token's flags.
    pub(crate) const fn of(flags: u8) -> Self {
        let bits = (flags & RUN) >> 3;
        // Stored so that no padding is zero: `tight` is kept as Tight 0, Open 1, Spaced 2.
        let tight = match bits >> 2 {
            0 => Spacing::Tight,
            1 => Spacing::Open,
            _ => Spacing::Spaced,
        };
        Self { open: Self::state(bits & 3), tight }
    }

    /// `flags` with this run.
    pub(crate) const fn into_flags(self, flags: u8) -> u8 {
        let tight = match self.tight {
            Spacing::Tight => 0,
            Spacing::Open => 1,
            Spacing::Spaced => 2,
        };
        (flags & !RUN) | ((Self::code(self.open) | tight << 2) << 3)
    }
}

/// Whether a token has a space before it, its padding taken into account.
pub(crate) const fn spaced(t: &Token) -> bool {
    Run::of(t.flags).space(t.flags & SPACE != 0)
}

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
