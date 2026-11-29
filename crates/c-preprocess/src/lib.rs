//! The C preprocessor: the translation-unit view of C.
//!
//! [`tx0_c`] parses a file as written, with directives in the tree and macros unexpanded.
//! This crate produces what the compiler sees instead: the tokens of a translation unit
//! after preprocessing, as C17 and C23 specify it, with the GNU extensions found in real
//! code. Each output token has a location in an [`ExpansionMap`], which gives where the
//! token was spelled and the chain of macro uses that put it in place, in the model of
//! clang's source locations.
//!
//! ```
//! use std::sync::Arc;
//! use tx0_c_preprocess::{Config, Profile, Session};
//!
//! let mut session = Session::new();
//! session.add_file("/src/a.c", "#define SQUARE(x) ((x) * (x))\nint n = SQUARE(3);\n");
//! let config = Config::new(Arc::new(Profile::gcc()));
//! let unit = session.preprocess(&config, "/src/a.c".as_ref());
//! assert_eq!(unit.text(&session), "int n = ( ( 3 ) * ( 3 ) ) ;");
//! ```
//!
//! What is supported:
//!
//! - Object-like and function-like macros, `#` and `##`, `__VA_ARGS__` and `__VA_OPT__`,
//!   GNU named variadic parameters (`args...`) and `, ## __VA_ARGS__`, with rescanning by
//!   Prosser's algorithm (see [`expand`](crate#macro-replacement)).
//! - `#if` and its relatives, including `#elifdef` and `#elifndef`, evaluated in 64-bit
//!   `intmax_t` and `uintmax_t`, with `defined`, `__has_include`, `__has_include_next`,
//!   `__has_embed`, and `__has_attribute`, `__has_c_attribute`, `__has_builtin`,
//!   `__has_feature` and `__has_extension`, which the [`Profile`] answers.
//! - `#include`, `#include_next` and `#import`, with the quote and angle-bracket search
//!   paths GCC uses, `#pragma once`, and files guarded as a whole by `#ifndef`, which are
//!   not read again while their macro is defined.
//! - `#line` and GCC's line markers, `_Pragma`, `#embed` with its parameters, `__FILE__`,
//!   `__LINE__`, `__COUNTER__`, `__INCLUDE_LEVEL__`, `__FILE_NAME__` and `__BASE_FILE__`.
//!   `__DATE__` and `__TIME__` are fixed strings, since output must not depend on the
//!   clock, unless the configuration gives `SOURCE_DATE_EPOCH`, as GCC reads it from its
//!   environment.
//! - Directives among the arguments of a macro, as GCC treats them: conditionals and
//!   definitions take effect, `#pragma` comes out before the expansion, the tokens of
//!   `#embed` are part of the arguments, and the end of a file `#include` reads there
//!   ends the arguments with an error.
//! - Directives that the preprocessor does not carry out, `#pragma` and `#ident`, are
//!   kept in the output as tokens with the [`DIRECTIVE`] flag, as `gcc -E` keeps them.
//! - What `gcc -E` prints for `-dD`, `-dN`, `-dM` and `-dI` ([`MacroDump`]) and for
//!   `-g3`: definitions and inclusions as directive lines in the output.
//! - GCC's assertions: `#assert`, `#unassert`, `#pred(answer)` and `#pred` in `#if`, the
//!   ones the profile predefines for the target, such as `#cpu(x86_64)`, and `-A`. With
//!   `-undef`, only the standard macros are predefined, and no assertions.
//! - Lexing as the standard and GCC's options have it. Trigraphs are replaced in the ISO
//!   modes before C23 and with `-trigraphs`, and a token's location still covers the
//!   characters as written; in the other modes they are left alone, with GCC's warning.
//!   From C99 on, identifiers may contain universal character names and UTF-8 in the
//!   ranges of C11; every spelling of one identifier is the same name, written in the
//!   output as GCC writes it, with `\U` and eight digits for each such character, while
//!   `#` keeps the spelling as written. System headers may have `//` comments in C89, and
//!   `-fno-dollars-in-identifiers` takes `$` out of identifiers.
//!
//! Configuration comes from a [`Config`], built by hand or from a `compile_commands.json`
//! entry ([`read_compile_commands`]), and a toolchain [`Profile`]: a built-in one for GCC
//! on x86-64 Linux, or one recorded from an installed compiler. The compiler is never run
//! while preprocessing. The compiler's own headers, such as `stddef.h`, and the headers of
//! musl and libc++ are [bundled](builtin), for a configuration that names their
//! directories.
//!
//! A [`Session`] holds the files read and a cache of headers. A header's output is cached
//! under its content fingerprint, its path and the configuration, together with the
//! definitions of the macros it looked at, and reused by later inclusions where those
//! macros are the same (see the [`cache`](crate#the-cache-of-headers)).
//!
//! The parser in [`tx0_c`] reads bytes, so [`Unit::parse`] renders the tokens as text,
//! one line per source line where the tokens came from a new line, with a space wherever
//! two tokens would otherwise run together, and parses that. [`Rendered::token_at`] maps
//! positions in the text back to tokens, and through the map to the source.
//!
//! # Macro replacement
//!
//! Every token carries a hide set, the names of the macros whose replacement produced it,
//! and a name in its own hide set is not replaced. This is Prosser's formulation of the
//! standard's rules, which GCC and clang implement with other means and the same results
//! on real code.
//!
//! Whether a space comes before a token that macro replacement put in place, which `#`
//! writes into its string, follows GCC's model of padding: a mark before each expansion,
//! one before each argument in place of a parameter, and one after each, read in order
//! before the next token (see `Run` in the source). So `#` gives what GCC gives even
//! after arguments and macros that expand to nothing.
//!
//! # The cache of headers
//!
//! While a header is read for the first time, every macro name it looks up before
//! defining it is recorded with the definition it had, which includes names that turn
//! out not to be macros. A later inclusion of the same file, by the same path and with the
//! same configuration, where all recorded names have the same definitions, copies the
//! recorded tokens and applies the recorded definitions instead of reading the header. A
//! header's entry refers to the entries of the headers it included, so tokens are stored
//! once. A header that uses `__COUNTER__` is reused only where the counter has the value it
//! had. One that uses `__INCLUDE_LEVEL__`, `__BASE_FILE__` or `#pragma push_macro` is not
//! cached, nor are those that include it.

// Directive and expansion code refers to many token kinds by name.
#![allow(clippy::wildcard_imports)]

mod assertion;
pub mod builtin;
mod cache;
mod config;
mod directive;
mod expand;
mod expr;
mod files;
mod inflate;
mod intern;
mod lex;
mod macros;
mod map;
mod noreturn;
mod pp;
pub mod profile;
mod render;
mod text;
mod token;

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use tx0_fingerprint::{Domain, Fingerprint};
use tx0_syntax::SyntaxTree;

pub use config::{
    CommandMacro, CompileCommand, Config, EmbedMode, MacroDump, Std, read_compile_commands, split_command,
    split_windows_command,
};
pub use files::FileId;
pub use intern::Sym;
pub use map::{ExpansionMap, Inclusion, LineMark, Step};
pub use noreturn::{NoreturnScanner, noreturn_names};
pub use pp::{MAX_ARGUMENT_NESTING, MAX_INCLUDED_BYTES, MAX_INCLUSIONS, MAX_MACRO_TOKENS, MAX_SCRATCH_BYTES};
pub use profile::Profile;
pub use render::Rendered;
pub use token::{DIRECTIVE, Kind, LINE_START, Loc, SPACE, Token};

/// Splits text into preprocessing tokens, without carrying out directives: the kind and
/// byte range of each. Line splices and comments are dropped; `::` is one token.
#[must_use]
pub fn tokenize(text: &[u8]) -> Vec<(Kind, Range<usize>)> {
    lex::tokens_with_ranges(text)
}

/// How serious a [`Diagnostic`] is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Severity {
    Warning,
    Error,
    /// The compiler would stop here, as for a missing header.
    Fatal,
}

/// A problem found while preprocessing.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Diagnostic {
    pub loc: Loc,
    pub severity: Severity,
    pub message: String,
}

/// Counts of what preprocessing a unit did.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Stats {
    /// Headers read from their text.
    pub headers_read: u32,
    /// Headers whose output came from the cache.
    pub cache_hits: u32,
    /// Headers read that could not be cached, because they or a header they included
    /// used `__INCLUDE_LEVEL__`, `__BASE_FILE__` or `#pragma push_macro`.
    pub uncacheable: u32,
    /// Inclusions skipped because the file's guard macro was defined.
    pub guard_skips: u32,
    /// Inclusions skipped because of `#pragma once` or `#import`.
    pub once_skips: u32,
    /// Output tokens copied from the cache.
    pub tokens_from_cache: u64,
}

/// The files read and the cache of headers, shared by the units preprocessed with it.
#[derive(Debug)]
pub struct Session {
    pub(crate) interner: intern::Interner,
    pub(crate) files: files::Files,
    pub(crate) cache: cache::Cache,
    pub(crate) caching: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    #[must_use]
    pub fn new() -> Self {
        Self {
            interner: intern::Interner::new(),
            files: files::Files::default(),
            cache: cache::Cache::default(),
            caching: true,
        }
    }

    /// Gives the text of a file, which takes precedence over the file system: for buffers
    /// of an editor, and for tests.
    pub fn add_file(&mut self, path: impl AsRef<Path>, text: impl AsRef<[u8]>) {
        self.files.add_overlay(path.as_ref(), Arc::from(text.as_ref()));
    }

    /// Turns the cache of headers on or off; it is on by default.
    pub fn set_caching(&mut self, on: bool) {
        self.caching = on;
    }

    /// Number of cached header entries.
    #[must_use]
    pub fn cached_headers(&self) -> usize {
        self.cache.len()
    }

    /// Bytes read from the file system so far.
    #[must_use]
    pub fn bytes_read(&self) -> u64 {
        self.files.bytes_read
    }

    /// Preprocesses the translation unit whose main file is `main`.
    pub fn preprocess(&mut self, config: &Config, main: &Path) -> Unit {
        pp::Pp::new(self, config).run_unit(main)
    }

    /// The spelling of a symbol.
    #[must_use]
    pub fn spelling(&self, sym: Sym) -> &[u8] {
        self.interner.get(sym)
    }

    /// The symbol of a spelling, if any token or name has had it.
    pub fn intern(&mut self, spelling: &[u8]) -> Sym {
        self.interner.intern(spelling)
    }

    #[must_use]
    pub fn file_path(&self, file: FileId) -> &Path {
        &self.files.get(file).path
    }

    #[must_use]
    pub fn file_text(&self, file: FileId) -> &[u8] {
        &self.files.get(file).text
    }

    /// The file and byte offset of a file location; `None` for other locations.
    #[must_use]
    pub fn locate(&self, loc: Loc) -> Option<(FileId, u32)> {
        loc.is_file().then(|| self.files.locate(loc))
    }

    /// The line and column, both from 1, of a byte offset in a file.
    #[must_use]
    pub fn line_column(&self, file: FileId, offset: u32) -> (u32, u32) {
        self.files.get(file).line_column(offset)
    }
}

/// Where a token is spelled.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Spelling {
    /// The file, or `None` for tokens made by `#`, `##` and `_Pragma`, which are spelled
    /// in the unit's scratch text.
    pub file: Option<FileId>,
    /// The byte range in the file or in the scratch text.
    pub range: Range<u32>,
}

/// A preprocessed translation unit.
#[derive(Clone, Debug, Default)]
pub struct Unit {
    pub tokens: Vec<Token>,
    pub map: ExpansionMap,
    pub diagnostics: Vec<Diagnostic>,
    /// The headers read or replayed, sorted.
    pub files: Vec<FileId>,
    pub stats: Stats,
    /// The main file, if it could be read.
    pub main: Option<FileId>,
    /// With [`Config::main_tokens_only`], the functions that declarations in the headers
    /// say do not return, sorted, since their tokens are not kept (see
    /// [`noreturn_names`]).
    pub noreturn: Vec<Vec<u8>>,
    /// The budget the unit reached, if it reached one (see [`MAX_MACRO_TOKENS`] and the
    /// others beside it). Preprocessing stopped there with a fatal error.
    pub exceeded: Option<String>,
    /// How the main file was lexed, which rendering follows.
    pub(crate) dialect: lex::Dialect,
}

impl Unit {
    /// Where the token at `index` is spelled.
    #[must_use]
    pub fn spelling(&self, session: &Session, index: usize) -> Spelling {
        let token = self.tokens[index];
        let loc = self.map.spelling(token.loc);
        if loc.is_scratch() {
            let start = token::small(loc.scratch_offset());
            let len = self.map.scratch_text(loc).iter().position(|&b| b == b'\n').unwrap_or(0);
            return Spelling { file: None, range: start..start + token::small(len) };
        }
        let (file, offset) = session.files.locate(loc);
        let len = if token.len == u16::MAX {
            let source = session.files.get(file);
            lex::raw_len(&source.text, offset as usize)
        } else {
            u32::from(token.len)
        };
        Spelling { file: Some(file), range: offset..offset + len }
    }

    /// The tokens' spellings separated by single spaces, for tests and quick looks.
    #[must_use]
    pub fn text(&self, session: &Session) -> String {
        let mut out = Vec::new();
        for (k, t) in self.tokens.iter().enumerate() {
            if k > 0 {
                out.push(b' ');
            }
            out.extend_from_slice(session.spelling(t.sym));
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    /// The tokens as C text that reads back to the same tokens. See [`Rendered`].
    #[must_use]
    pub fn render(&self, session: &Session) -> Rendered {
        render::render(self, session)
    }

    /// Renders the unit and parses the text with [`tx0_c::parse`].
    #[must_use]
    pub fn parse(&self, session: &Session) -> (Rendered, SyntaxTree) {
        let rendered = self.render(session);
        let tree = tx0_c::parse(&rendered.text);
        (rendered, tree)
    }

    /// A fingerprint of everything the unit read: the main file and every header, by
    /// content. An edited header changes the fingerprint of exactly the units that
    /// included it.
    #[must_use]
    pub fn content_fingerprint(&self, session: &Session) -> Fingerprint {
        static DOMAIN: Domain = Domain::new("tx0 c unit content v1");
        let mut hasher = DOMAIN.hasher();
        for file in self.main.iter().chain(&self.files) {
            hasher.write(session.files.get(*file).fingerprint.as_bytes());
        }
        hasher.finish()
    }

    /// The presumed file name and line of the token at `index`, as `#line` and line
    /// markers set them, at the outermost macro use that put it in place. Without a
    /// `#line` name, the name is the path the file was first read by.
    #[must_use]
    pub fn presumed_location(&self, session: &Session, index: usize) -> Option<(Vec<u8>, u32)> {
        let (file, line) = self.presumed_line(session, index)?;
        let point = self.map.expansion_point(self.tokens[index].loc);
        let name = self
            .map
            .line_marks
            .iter()
            .rev()
            .filter(|m| m.at <= point && session.locate(m.at).is_some_and(|(f, _)| f == file))
            .find_map(|m| m.name);
        let name = match name {
            Some(name) => session.spelling(name).to_vec(),
            None => session.file_path(file).as_os_str().as_encoded_bytes().to_vec(),
        };
        Some((name, line))
    }

    /// The file and presumed line of the token at `index`, as `#line` and line markers
    /// number it, at the outermost macro use that put it in place.
    #[must_use]
    pub fn presumed_line(&self, session: &Session, index: usize) -> Option<(FileId, u32)> {
        // The tokens of a directive kept in the output are on the line of its `#`.
        let index = if self.tokens[index].flags & DIRECTIVE == 0 {
            index
        } else {
            (0..=index).rev().find(|&k| self.tokens[k].flags & LINE_START != 0).unwrap_or(index)
        };
        let point = self.map.expansion_point(self.tokens[index].loc);
        let (file, offset) = session.locate(point)?;
        let line = session.line_column(file, offset).0;
        let mark = self
            .map
            .line_marks
            .iter()
            .rev()
            .find(|m| m.at <= point && session.locate(m.at).is_some_and(|(f, _)| f == file));
        Some(match mark {
            Some(mark) => {
                let at = session.line_column(file, session.locate(mark.at).map_or(0, |(_, o)| o)).0;
                (file, mark.line.wrapping_add(line.saturating_sub(at + 1)))
            }
            None => (file, line),
        })
    }
}
