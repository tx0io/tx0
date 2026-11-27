//! The expansion map: where each token of a unit comes from.
//!
//! A token read from a file has that file position as its location. A token that macro
//! replacement put in place has a location of its own, an entry, which records where the
//! token was spelled and which expansion put it there. An expansion records the macro and
//! the location of its name where it was used, which may itself be an entry, so that
//! following expansions outwards gives the chain of macro uses down to the file. Tokens
//! made by `#` and `##` are spelled in the unit's scratch text.
//!
//! This is the model of clang's source locations: an entry of a macro's body is spelled in
//! the definition, an entry of an argument is spelled where the argument was written, and
//! both expand at the use of the macro.

use std::ops::Range;

use crate::files::FileId;
use crate::intern::Sym;
use crate::token::Loc;

/// A location made by macro replacement.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Entry {
    /// The location the token had before this replacement.
    pub(crate) spelling: Loc,
    /// The index of the expansion, with [`ARGUMENT`] set for a token of an argument.
    pub(crate) expansion: u32,
}

/// Flag of [`Entry::expansion`]: the token came from an argument.
pub(crate) const ARGUMENT: u32 = 1 << 31;

/// One use of a macro.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Expansion {
    pub(crate) name: Sym,
    /// The location of the macro's name where it was used.
    pub(crate) invocation: Loc,
}

/// A file read into a unit, and the tokens of the unit that came from it and from the
/// files it included in turn.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Inclusion {
    pub file: FileId,
    /// The `#include` directive, by the location of its `#`, or none for the main file and
    /// for files the command line includes.
    pub from: Option<Loc>,
    /// The range of output tokens.
    pub tokens: Range<u32>,
    /// Whether the file came from the cache of headers rather than from reading it.
    pub cached: bool,
}

/// The effect of a `#line` directive: from `at` on, lines are numbered from `line`, and
/// the file is called `name` if one was given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LineMark {
    pub at: Loc,
    pub line: u32,
    pub name: Option<Sym>,
}

/// One step of the chain of macro uses that put a token in place, innermost first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Step {
    pub macro_name: Sym,
    /// Where the macro's name was used.
    pub invocation: Loc,
    /// The token was part of an argument of this macro rather than of its body.
    pub argument: bool,
}

/// Where each token of a unit comes from. See the [module documentation](self).
#[derive(Clone, Debug, Default)]
pub struct ExpansionMap {
    pub(crate) entries: Vec<Entry>,
    pub(crate) expansions: Vec<Expansion>,
    pub(crate) scratch: Vec<u8>,
    pub(crate) inclusions: Vec<Inclusion>,
    pub(crate) line_marks: Vec<LineMark>,
}

impl ExpansionMap {
    /// The location where the token at `loc` is spelled: a file position, or a position in
    /// the scratch text for tokens made by `#` and `##`.
    #[must_use]
    pub fn spelling(&self, mut loc: Loc) -> Loc {
        while !loc.is_file() && !loc.is_scratch() {
            loc = self.entries[loc.entry_index()].spelling;
        }
        loc
    }

    /// The file position where the token at `loc` appears after expansion: the outermost
    /// macro use that put it in place, or its own position if no macro did.
    #[must_use]
    pub fn expansion_point(&self, mut loc: Loc) -> Loc {
        loop {
            if loc.is_file() {
                return loc;
            }
            if loc.is_scratch() {
                return loc;
            }
            let entry = self.entries[loc.entry_index()];
            loc = self.expansions[(entry.expansion & !ARGUMENT) as usize].invocation;
        }
    }

    /// The macro uses that put the token at `loc` in place, innermost first. For a token
    /// of an argument, the next step is where the argument was written; for a token of a
    /// body, it is where the macro was used.
    #[must_use]
    pub fn chain(&self, mut loc: Loc) -> Vec<Step> {
        let mut steps = Vec::new();
        while !loc.is_file() && !loc.is_scratch() {
            let entry = self.entries[loc.entry_index()];
            let argument = entry.expansion & ARGUMENT != 0;
            let expansion = self.expansions[(entry.expansion & !ARGUMENT) as usize];
            steps.push(Step { macro_name: expansion.name, invocation: expansion.invocation, argument });
            loc = if argument { entry.spelling } else { expansion.invocation };
        }
        steps
    }

    /// The immediate expansion of a macro location: its macro, its use and whether the
    /// token came from an argument. `None` for file and scratch locations.
    #[must_use]
    pub fn step(&self, loc: Loc) -> Option<Step> {
        if loc.is_file() || loc.is_scratch() {
            return None;
        }
        let entry = self.entries[loc.entry_index()];
        let expansion = self.expansions[(entry.expansion & !ARGUMENT) as usize];
        Some(Step {
            macro_name: expansion.name,
            invocation: expansion.invocation,
            argument: entry.expansion & ARGUMENT != 0,
        })
    }

    /// The scratch text from a scratch location on.
    #[must_use]
    pub fn scratch_text(&self, loc: Loc) -> &[u8] {
        &self.scratch[loc.scratch_offset()..]
    }

    /// The files read into the unit, in the order they were entered.
    #[must_use]
    pub fn inclusions(&self) -> &[Inclusion] {
        &self.inclusions
    }

    /// The effects of `#line` directives, in the order they were read.
    #[must_use]
    pub fn line_marks(&self) -> &[LineMark] {
        &self.line_marks
    }

    /// Number of macro locations, a measure of the map's size.
    #[must_use]
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn add_expansion(&mut self, name: Sym, invocation: Loc) -> u32 {
        let index = u32::try_from(self.expansions.len()).expect("fewer than 2^31 expansions");
        self.expansions.push(Expansion { name, invocation });
        index
    }

    pub(crate) fn add_entry(&mut self, spelling: Loc, expansion: u32) -> Loc {
        let loc = Loc::entry(self.entries.len());
        assert!(!loc.is_scratch(), "fewer than 2^30 macro locations in a unit");
        self.entries.push(Entry { spelling, expansion });
        loc
    }

    pub(crate) fn add_scratch(&mut self, text: &[u8]) -> Loc {
        let loc = Loc::scratch(self.scratch.len());
        self.scratch.extend_from_slice(text);
        self.scratch.push(b'\n');
        loc
    }
}
