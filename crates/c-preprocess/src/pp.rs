//! The preprocessor of one translation unit: files, include resolution and output.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tx0_fingerprint::Fingerprint;

use crate::cache::{CacheKey, Recorder, Segment};
use crate::config::MacroDump;
use crate::config::{Config, EmbedMode};
use crate::files::FileId;
use crate::intern::{FxMap, Sym, sym};
use crate::lex::{Dialect, Lexer};
use crate::macros::{Builtin, HideSets, Macro, Shape};
use crate::token::{Kind, LINE_START, Loc, RUN, Run, SPACE, Token, small, spaced};
use crate::{Diagnostic, Session, Severity, Unit};

/// What is known about whether a file is guarded as a whole by `#ifndef X` ... `#endif`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Guard {
    /// Nothing significant has been read yet.
    Start,
    /// Inside the guarding conditional, which is the one at this depth.
    Inside(Sym, usize),
    /// After its `#endif`, with nothing significant since.
    After(Sym),
    /// The file is not guarded as a whole.
    No,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cond {
    /// Some group of this conditional has been taken.
    pub(crate) taken: bool,
    pub(crate) seen_else: bool,
    pub(crate) loc: Loc,
}

#[derive(Debug)]
pub(crate) struct Frame {
    pub(crate) file: FileId,
    pub(crate) lexer: Lexer,
    /// The path the file was found by, as `__FILE__` shows it.
    pub(crate) path: PathBuf,
    /// `__FILE__`, which `#line` may change.
    pub(crate) presumed: Sym,
    /// Added to physical line numbers, as `#line` sets it.
    pub(crate) line_delta: i64,
    /// The index in the search path where the file was found, for `#include_next`.
    pub(crate) dir_index: Option<usize>,
    pub(crate) conds: Vec<Cond>,
    pub(crate) guard: Guard,
    /// A recorder for the cache of headers belongs to this frame.
    pub(crate) recording: bool,
    /// The index of the file's entry in the unit's inclusions.
    pub(crate) inclusion: usize,
    /// Tokens from this file are dropped, as for `-imacros`.
    pub(crate) discard: bool,
    /// A system header: found in a system directory, or so marked by
    /// `#pragma GCC system_header` or a line marker. It may have `//` comments in C89.
    pub(crate) system: bool,
}

/// How a file is read: see the fields of the same names in [`Frame`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reading {
    pub(crate) recording: bool,
    pub(crate) discard: bool,
    pub(crate) system: bool,
}

/// The preprocessor of one translation unit.
#[allow(clippy::struct_excessive_bools, reason = "independent states of reading")]
pub(crate) struct Pp<'a> {
    pub(crate) s: &'a mut Session,
    pub(crate) config: &'a Config,
    pub(crate) c23: bool,
    pub(crate) dialect: Dialect,
    pub(crate) gnu: bool,
    pub(crate) search: Vec<PathBuf>,
    pub(crate) angle_start: usize,
    /// The index in `search` from which on directories hold system headers.
    pub(crate) system_start: usize,
    pub(crate) trigraphs: bool,
    pub(crate) config_fingerprint: Fingerprint,
    pub(crate) defs: Vec<Option<Arc<Macro>>>,
    pub(crate) hides: HideSets,
    /// Tokens to read before the file, last first.
    pub(crate) pending: Vec<Token>,
    /// While a token list is expanded on its own, the length of `pending` below which
    /// reading stops.
    pub(crate) floor: Option<usize>,
    /// Tokens that are finished, such as those of `_Pragma`, returned before anything else.
    pub(crate) ready: Vec<Token>,
    /// `LINE_START` of a macro use that expanded to nothing, given to the next token.
    pub(crate) carry: u8,
    /// Padding read since the last token returned, put before the next one.
    pub(crate) carry_run: Run,
    pub(crate) frames: Vec<Frame>,
    pub(crate) unit: Unit,
    pub(crate) once: BTreeSet<FileId>,
    pub(crate) counter: u64,
    /// Expanding the expression of `#if`, where `defined` is an operator.
    pub(crate) in_if: bool,
    /// Collecting the arguments of a macro.
    pub(crate) collecting: u32,
    /// Looking for the `(` after the name of a function-like macro.
    pub(crate) peeking: bool,
    pub(crate) recorders: Vec<Recorder>,
    /// For each symbol, the recorder that last saw it looked up.
    pub(crate) seen: Vec<u32>,
    pub(crate) next_recorder: u32,
    /// `#pragma push_macro`.
    pub(crate) pushed: FxMap<Sym, Vec<Option<Arc<Macro>>>>,
    pub(crate) base_file: Sym,
    /// `__DATE__` and `__TIME__`, once used.
    pub(crate) date_time: Option<(Vec<u8>, Vec<u8>)>,
    /// Answers of each asserted predicate.
    pub(crate) assertions: BTreeMap<Sym, Vec<crate::assertion::Answer>>,
    pub(crate) openmp: bool,
    /// With `main_tokens_only`: what the text of headers declares not to return, read
    /// without expanding it, and the names found since the current segment of the header
    /// cache began.
    pub(crate) skimmed: crate::NoreturnScanner,
    pub(crate) skimmed_names: Vec<Vec<u8>>,
    /// With `main_tokens_only`, set by the first fatal error, after which nothing more
    /// is read: a caller that keeps only the main file has no use for a unit that failed.
    pub(crate) halted: bool,
    /// Whether the unit is C++, which `__has_builtin` and `__has_cpp_attribute` answer for.
    pub(crate) cplusplus: bool,
    /// Token lists expanded on their own inside one another, as nested macro arguments are.
    pub(crate) nesting: u32,
    /// Files entered or replayed so far, and their bytes, against [`MAX_INCLUSIONS`] and
    /// [`MAX_INCLUDED_BYTES`].
    pub(crate) inclusions: usize,
    pub(crate) included_bytes: u64,
}

/// GCC's limit on the depth of `#include`.
const MAX_INCLUDE_DEPTH: usize = 200;

// The budgets of one unit. Real units stay far below each; generated or hostile input, such
// as macros that double their argument at every level or a header without a guard that
// includes itself twice, would otherwise grow without bound in time and memory. A unit that
// reaches one stops with a fatal error that names the budget (see [`Unit::exceeded`]), and
// its file is read as written.

/// Macro locations of a unit: one for every token a replacement puts in place.
pub const MAX_MACRO_TOKENS: usize = 1 << 23;
/// Bytes of the tokens made by `#` and `##` in a unit.
pub const MAX_SCRATCH_BYTES: usize = 64 << 20;
/// Token lists expanded on their own inside one another, as the arguments of macros used in
/// the arguments of macros are. Each level is a few frames of the stack.
pub const MAX_ARGUMENT_NESTING: u32 = 256;
/// Files entered or replayed from the cache in a unit, guard and `#pragma once` skips not
/// counted.
pub const MAX_INCLUSIONS: usize = 1 << 15;
/// Bytes of the files entered or replayed in a unit.
pub const MAX_INCLUDED_BYTES: u64 = 1 << 30;

impl<'a> Pp<'a> {
    pub(crate) fn new(s: &'a mut Session, config: &'a Config) -> Self {
        let (search, angle_start, system_start) = config.search_path();
        let mut pp = Self {
            config_fingerprint: config.fingerprint(),
            s,
            config,
            c23: config.std.c23(),
            dialect: config.dialect(),
            gnu: config.std.gnu,
            search,
            angle_start,
            system_start,
            trigraphs: config.replaces_trigraphs(),
            defs: Vec::new(),
            hides: HideSets::new(),
            pending: Vec::new(),
            floor: None,
            ready: Vec::new(),
            carry: 0,
            carry_run: Run::NONE,
            frames: Vec::new(),
            unit: Unit { dialect: config.dialect(), ..Unit::default() },
            once: BTreeSet::new(),
            counter: 0,
            in_if: false,
            collecting: 0,
            peeking: false,
            recorders: Vec::new(),
            seen: Vec::new(),
            next_recorder: 1,
            pushed: FxMap::default(),
            base_file: sym::EMPTY,
            date_time: None,
            assertions: BTreeMap::new(),
            openmp: config.flags.iter().any(|f| f == "-fopenmp"),
            skimmed: crate::NoreturnScanner::unexpanded(),
            skimmed_names: Vec::new(),
            halted: false,
            cplusplus: config.is_cplusplus(),
            nesting: 0,
            inclusions: 0,
            included_bytes: 0,
        };
        for (name, builtin) in [
            (sym::FILE, Builtin::File),
            (sym::FILE_NAME, Builtin::FileName),
            (sym::BASE_FILE, Builtin::BaseFile),
            (sym::LINE, Builtin::Line),
            (sym::COUNTER, Builtin::Counter),
            (sym::INCLUDE_LEVEL, Builtin::IncludeLevel),
            (sym::DATE, Builtin::Date),
            (sym::TIME, Builtin::Time),
            (sym::TIMESTAMP, Builtin::Timestamp),
            (sym::HAS_INCLUDE, Builtin::HasInclude),
            (sym::HAS_INCLUDE_NEXT, Builtin::HasIncludeNext),
            (sym::HAS_EMBED, Builtin::HasEmbed),
            (sym::HAS_ATTRIBUTE, Builtin::HasAttribute),
            (sym::HAS_CPP_ATTRIBUTE, Builtin::HasCppAttribute),
            (sym::HAS_C_ATTRIBUTE, Builtin::HasCAttribute),
            (sym::HAS_BUILTIN, Builtin::HasBuiltinFunction),
            (sym::HAS_FEATURE, Builtin::HasFeature),
            (sym::HAS_EXTENSION, Builtin::HasExtension),
        ] {
            pp.set_macro(name, Some(Arc::new(Macro::builtin(name, builtin))));
        }
        pp
    }

    /// Preprocesses the unit whose main file is `main`.
    pub(crate) fn run_unit(mut self, main: &Path) -> Unit {
        let builtin = self.config.builtin_text();
        let file = self.s.files.make("<built-in>", builtin.as_bytes());
        self.run_file(file, PathBuf::from("<built-in>"), None, true);
        let command_line = self.config.command_line_text();
        let file = self.s.files.make("<command-line>", command_line.as_bytes());
        self.run_file(file, PathBuf::from("<command-line>"), None, true);
        self.base_file = self.s.interner.intern(main.as_os_str().as_encoded_bytes());
        let Some(main_file) = self.s.files.open(main) else {
            self.diagnose(Loc(0), Severity::Fatal, format!("{}: cannot read the file", main.display()));
            return self.unit;
        };
        self.unit.main = Some(main_file);
        for path in self.config.macro_files.clone() {
            self.forced_include(&path, true);
        }
        for path in self.config.forced_includes.clone() {
            self.forced_include(&path, false);
        }
        self.run_file(main_file, main.to_path_buf(), None, false);
        if self.config.macro_dump == MacroDump::Only {
            self.dump_all_macros();
        }
        let mut files: Vec<FileId> = self.unit.files.clone();
        files.sort_unstable();
        files.dedup();
        self.unit.files = files;
        self.unit
    }

    /// `-dM`: the definitions of all macros, sorted by name.
    fn dump_all_macros(&mut self) {
        let mut defs: Vec<Arc<Macro>> =
            self.defs.iter().flatten().filter(|m| !matches!(m.shape, Shape::Builtin(_))).cloned().collect();
        defs.sort_by(|a, b| self.s.interner.get(a.name).cmp(self.s.interner.get(b.name)));
        for def in defs {
            let tokens = self.definition_tokens(&def, false);
            let at = Token::new(Kind::Ident, def.name, def.loc, 0);
            self.dump_directive(at, b"define", tokens);
        }
    }

    /// `-include` and `-imacros`: searched in the working directory first, then as
    /// `#include "..."` is.
    fn forced_include(&mut self, path: &Path, discard: bool) {
        let direct = if path.is_absolute() { path.to_path_buf() } else { self.config.directory.join(path) };
        let found = match self.s.files.open(&direct) {
            Some(file) => Some((file, path.to_path_buf(), None)),
            None => self.search_from(path.as_os_str().as_encoded_bytes(), 0),
        };
        let Some((file, found_path, dir_index)) = found else {
            self.diagnose(Loc(0), Severity::Fatal, format!("{}: no such file", path.display()));
            return;
        };
        if discard {
            self.run_file(file, found_path, dir_index, true);
        } else {
            let depth = self.frames.len();
            self.enter_include(file, found_path, dir_index, None, false);
            if self.frames.len() > depth {
                self.run(depth);
            }
        }
    }

    /// Reads a file that is not included by another, such as the main file.
    fn run_file(&mut self, file: FileId, path: PathBuf, dir_index: Option<usize>, discard: bool) {
        let depth = self.frames.len();
        let how = Reading { recording: false, discard, system: false };
        self.push_frame(file, path, dir_index, None, how);
        self.run(depth);
    }

    pub(crate) fn push_frame(
        &mut self,
        file: FileId,
        path: PathBuf,
        dir_index: Option<usize>,
        from: Option<Loc>,
        how: Reading,
    ) {
        let Reading { recording, discard, system } = how;
        let source = self.s.files.get(file);
        let dialect = self.frame_dialect(system);
        let lexer = if self.trigraphs && !source.trigraphs().is_empty() {
            Lexer::with_trigraphs(source.replaced_text(), source.text.clone(), source.base, dialect)
        } else {
            Lexer::new(source.text.clone(), source.base, dialect)
        };
        if !self.trigraphs && !source.trigraphs().is_empty() {
            self.warn_trigraphs(file, system);
        }
        let presumed = self.s.interner.intern(path.as_os_str().as_encoded_bytes());
        let start = small(self.unit.tokens.len());
        self.unit.map.inclusions.push(crate::map::Inclusion {
            file,
            from,
            tokens: start..start,
            cached: false,
        });
        self.frames.push(Frame {
            file,
            lexer,
            path,
            presumed,
            line_delta: 0,
            dir_index,
            conds: Vec::new(),
            guard: Guard::Start,
            recording,
            inclusion: self.unit.map.inclusions.len() - 1,
            discard,
            system,
        });
    }

    /// The dialect of a file: system headers may have `//` comments whatever the standard.
    pub(crate) fn frame_dialect(&self, system: bool) -> Dialect {
        Dialect { line_comments: self.dialect.line_comments || system, ..self.dialect }
    }

    /// Marks the file on top of the stack as a system header, or not, from here on.
    pub(crate) fn set_system(&mut self, system: bool) {
        let dialect = self.frame_dialect(system);
        if let Some(frame) = self.frames.last_mut() {
            frame.system = system;
            frame.lexer.set_dialect(dialect);
        }
    }

    /// GCC's warnings about trigraphs that are not replaced, outside comments.
    fn warn_trigraphs(&mut self, file: FileId, system: bool) {
        let source = self.s.files.get(file);
        let line_comments = self.frame_dialect(system).line_comments;
        let sites = crate::text::trigraphs_outside_comments(&source.text, source.trigraphs(), line_comments);
        let base = source.base;
        for site in sites {
            let c = char::from(self.s.files.get(file).text[site as usize + 2]);
            let message = format!("trigraph ??{c} ignored, use -trigraphs to enable");
            self.diagnose(Loc(base + site), Severity::Warning, message);
        }
    }

    /// Reads until the file at depth `depth` has ended.
    pub(crate) fn run(&mut self, depth: usize) {
        loop {
            if self.halted {
                self.frames.truncate(depth);
                return;
            }
            if self.config.main_tokens_only && self.frames.len() > 1 && self.pending.is_empty() {
                // A header: only its directives count, so its text is not expanded.
                let t = self.lex_file();
                if t.kind == Kind::Eof {
                    self.leave_file();
                    if self.frames.len() <= depth {
                        return;
                    }
                    continue;
                }
                if !self.frames.last().is_some_and(|f| f.discard) {
                    self.skim(t);
                }
                continue;
            }
            let t = self.expand_next();
            if t.kind == Kind::Eof {
                self.leave_file();
                if self.frames.len() <= depth {
                    return;
                }
                continue;
            }
            self.emit(t);
        }
    }

    pub(crate) fn emit(&mut self, mut t: Token) {
        if self.frames.last().is_some_and(|f| f.discard) || self.config.macro_dump == MacroDump::Only {
            return;
        }
        if self.config.main_tokens_only && self.frames.len() > 1 {
            // The first token of a header comes this way, from the directive that
            // included it.
            self.skim(t);
            return;
        }
        t.hide = 0;
        if t.flags & RUN != 0 {
            let space = if spaced(&t) { SPACE } else { 0 };
            t.flags = (t.flags & !(RUN | SPACE)) | space;
        }
        self.unit.tokens.push(t);
    }

    /// Notes a token of a header's text that is not kept, for what it declares not to
    /// return.
    fn skim(&mut self, t: Token) {
        self.skimmed.feed(self.s.interner.get(t.sym));
        for name in self.skimmed.take() {
            if !self.unit.noreturn.contains(&name) {
                self.unit.noreturn.push(name.clone());
            }
            self.skimmed_names.push(name);
        }
    }

    /// Ends the file on top of the stack.
    fn leave_file(&mut self) {
        let Some(frame) = self.frames.last() else { return };
        for cond in frame.conds.clone().iter().rev() {
            self.diagnose(cond.loc, Severity::Error, "unterminated conditional directive".into());
        }
        let frame = self.frames.pop().expect("a frame");
        let end = small(self.unit.tokens.len());
        self.unit.map.inclusions[frame.inclusion].tokens.end = end;
        let source = self.s.files.get_mut(frame.file);
        match frame.guard {
            Guard::After(name) if !source.unguarded => source.guard = Some(name),
            _ => {
                source.guard = None;
                source.unguarded = true;
            }
        }
        if frame.recording {
            let from = self.unit.map.inclusions[frame.inclusion].from;
            let entry = self.finish_recorder();
            self.after_child(entry, from);
        }
        if self.config.main_tokens_only && self.frames.len() == 1 {
            self.drop_header_tokens(frame.inclusion);
        }
    }

    /// Drops the tokens of a header the main file included, and of the headers it
    /// included, keeping the functions they declare not to return.
    fn drop_header_tokens(&mut self, inclusion: usize) {
        let start = self.unit.map.inclusions[inclusion].tokens.start as usize;
        let names = crate::noreturn_names(
            self.unit.tokens[start.min(self.unit.tokens.len())..].iter().map(|t| self.s.interner.get(t.sym)),
        );
        for name in names {
            if !self.unit.noreturn.contains(&name) {
                self.unit.noreturn.push(name);
            }
        }
        self.unit.tokens.truncate(start);
        let at = small(start);
        for later in &mut self.unit.map.inclusions[inclusion..] {
            later.tokens = at..at;
        }
    }

    /// The next token of the file on top of the stack, directives carried out.
    pub(crate) fn lex_file(&mut self) -> Token {
        loop {
            let Some(frame) = self.frames.last_mut() else {
                return Token::eof(Loc(0));
            };
            let t = frame.lexer.next(&mut self.s.interner);
            if t.kind == Kind::Hash && t.flags & LINE_START != 0 {
                if self.peeking {
                    // As in GCC, a directive ends the search for the `(` of a macro use:
                    // the name stays as it is, and the directive is read after it.
                    frame.lexer.rewind(t);
                    return Token::new(Kind::Placemarker, sym::EMPTY, t.loc, 0);
                }
                self.directive(t);
                // Tokens a directive gives, such as those of `#embed`, come first.
                if let Some(t) = self.pending.pop() {
                    return t;
                }
                continue;
            }
            if t.kind != Kind::Eof && !matches!(frame.guard, Guard::Inside(..)) {
                frame.guard = Guard::No;
            }
            return t;
        }
    }

    /// The next token before expansion: from `pending`, else from the file. Padding is
    /// added to the padding before the next token returned.
    #[inline]
    pub(crate) fn next_raw(&mut self) -> Token {
        loop {
            let t = self.next_any();
            if t.kind != Kind::Padding {
                return t;
            }
            self.carry_run = self.carry_run.then(Run::of(t.flags));
        }
    }

    /// The next token before expansion, padding included.
    #[inline]
    pub(crate) fn next_any(&mut self) -> Token {
        if self.halted {
            return Token::eof(Loc(0));
        }
        if self.pending.len() > self.floor.unwrap_or(0) {
            return self.pending.pop().expect("a pending token");
        }
        if self.floor.is_some() {
            return Token::eof(Loc(0));
        }
        self.lex_file()
    }

    /// Stops the unit at a budget: a fatal error that names it, after which nothing more is
    /// read, whatever the configuration.
    pub(crate) fn exhaust(&mut self, loc: Loc, budget: String) {
        if self.halted && self.unit.exceeded.is_some() {
            return;
        }
        self.diagnose(loc, Severity::Fatal, format!("{budget}; preprocessing stopped"));
        self.unit.exceeded = Some(budget);
        self.halted = true;
        self.pending.clear();
        self.ready.clear();
    }

    /// Whether the macro replacements of the unit have reached their budget, which stops it.
    pub(crate) fn over_budget(&mut self, loc: Loc) -> bool {
        if self.halted {
            return true;
        }
        if self.unit.map.entries.len() > MAX_MACRO_TOKENS {
            self.exhaust(loc, format!("macro expansion exceeds its budget of {MAX_MACRO_TOKENS} tokens"));
            return true;
        }
        if self.unit.map.scratch.len() > MAX_SCRATCH_BYTES {
            self.exhaust(
                loc,
                format!("tokens made by # and ## exceed their budget of {} MiB", MAX_SCRATCH_BYTES >> 20),
            );
            return true;
        }
        false
    }

    /// Counts a file entered or replayed against the budgets of inclusions, and whether it
    /// is over them, which stops the unit.
    pub(crate) fn over_inclusion_budget(&mut self, file: FileId, from: Loc) -> bool {
        if self.halted {
            return true;
        }
        self.inclusions += 1;
        self.included_bytes += self.s.files.get(file).text.len() as u64;
        if self.inclusions > MAX_INCLUSIONS {
            self.exhaust(from, format!("inclusions exceed their budget of {MAX_INCLUSIONS} files"));
            return true;
        }
        if self.included_bytes > MAX_INCLUDED_BYTES {
            self.exhaust(
                from,
                format!("included files exceed their budget of {} MiB", MAX_INCLUDED_BYTES >> 20),
            );
            return true;
        }
        false
    }

    pub(crate) fn diagnose(&mut self, loc: Loc, severity: Severity, message: String) {
        self.halted |= severity == Severity::Fatal && self.config.main_tokens_only;
        self.unit.diagnostics.push(Diagnostic { loc, severity, message });
    }

    pub(crate) fn spelling(&self, sym: Sym) -> &[u8] {
        self.s.interner.get(sym)
    }

    /// The macro named `sym`, recorded as tested by the headers being read.
    #[inline]
    pub(crate) fn lookup(&mut self, sym: Sym) -> Option<Arc<Macro>> {
        let def = self.defs.get(sym.index()).and_then(Clone::clone);
        if !self.recorders.is_empty() {
            self.record_lookup(sym, def.as_ref());
        }
        def
    }

    pub(crate) fn is_defined(&mut self, sym: Sym) -> bool {
        self.lookup(sym).is_some()
    }

    /// Defines or removes a macro.
    pub(crate) fn set_macro(&mut self, sym: Sym, def: Option<Arc<Macro>>) {
        let index = sym.index();
        if index >= self.defs.len() {
            self.defs.resize(self.s.interner.len().max(index + 1), None);
        }
        self.defs[index] = def;
        if let Some(recorder) = self.recorders.last_mut() {
            recorder.touched.insert(sym);
        }
    }

    /// The physical line, from 1, of a file location.
    pub(crate) fn physical_line(&self, loc: Loc) -> u32 {
        let (file, offset) = self.s.files.locate(loc);
        self.s.files.get(file).line_column(offset).0
    }

    /// Resolves a header name: the file, the path it was found by and the index in the
    /// search path.
    pub(crate) fn find_include(
        &mut self,
        name: &[u8],
        angle: bool,
        next: bool,
    ) -> Option<(FileId, PathBuf, Option<usize>)> {
        let path = Path::new(std::ffi::OsStr::from_encoded_bytes_unchecked_safe(name));
        if path.is_absolute() {
            return self.s.files.open(path).map(|f| (f, path.to_path_buf(), None));
        }
        let frame = self.frames.last()?;
        let in_main = self.frames.len() <= 1 || frame.discard;
        if next && !in_main {
            let start = frame.dir_index.map_or(0, |i| i + 1);
            return self.search_from(name, start);
        }
        if angle {
            return self.search_from(name, self.angle_start);
        }
        let dir = frame.path.parent().map(Path::to_path_buf).unwrap_or_default();
        let candidate = dir.join(path);
        if let Some(file) = self.s.files.open(&candidate) {
            return Some((file, candidate, None));
        }
        self.search_from(name, 0)
    }

    pub(crate) fn search_from(
        &mut self,
        name: &[u8],
        start: usize,
    ) -> Option<(FileId, PathBuf, Option<usize>)> {
        let path = Path::new(std::ffi::OsStr::from_encoded_bytes_unchecked_safe(name));
        for i in start..self.search.len() {
            let candidate = self.search[i].join(path);
            if let Some(file) = self.s.files.open(&candidate) {
                return Some((file, candidate, Some(i)));
            }
        }
        None
    }

    /// Enters an included file, unless it is to be skipped, or replays it from the cache.
    pub(crate) fn enter_include(
        &mut self,
        file: FileId,
        path: PathBuf,
        dir_index: Option<usize>,
        from: Option<Loc>,
        import: bool,
    ) {
        if self.skips_inclusion(file, from.unwrap_or(Loc(0)), import) {
            return;
        }
        self.unit.files.push(file);
        let path_sym = self.s.interner.intern(path.as_os_str().as_encoded_bytes());
        // A header found beside the including file is a system header if that one is.
        let system = match dir_index {
            Some(i) => i >= self.system_start,
            None => self.frames.last().is_some_and(|f| f.system),
        };
        let key = CacheKey {
            content: self.s.files.get(file).fingerprint,
            path: path_sym,
            dir: dir_index.map_or(u32::MAX, small),
            config: self.config_fingerprint,
            system,
        };
        if !self.s.caching {
            self.unit.stats.headers_read += 1;
            let how = Reading { recording: false, discard: false, system };
            self.push_frame(file, path, dir_index, from, how);
            return;
        }
        self.close_segment();
        if let Some(entry) = self.cache_lookup(&key) {
            self.unit.stats.cache_hits += 1;
            self.replay(entry, from, true);
            self.after_child(Some(entry), from);
            return;
        }
        self.unit.stats.headers_read += 1;
        self.start_recorder(key, file);
        self.push_frame(file, path, dir_index, from, Reading { recording: true, discard: false, system });
    }

    /// Whether an inclusion is skipped: too deep, a file included once, or one whose guard
    /// macro is defined. `#import` skips a file included before in any way, as GCC does;
    /// since that depends on more than the cache notes, a header that uses it is not
    /// cached.
    fn skips_inclusion(&mut self, file: FileId, from: Loc, import: bool) -> bool {
        if self.frames.len() >= MAX_INCLUDE_DEPTH {
            self.diagnose(from, Severity::Fatal, "#include nested too deeply".into());
            return true;
        }
        if self.is_once(file) || import && self.unit.files.contains(&file) {
            self.unit.stats.once_skips += 1;
            return true;
        }
        if import {
            self.poison();
            self.mark_once(file);
        }
        if let Some(guard) = self.s.files.get(file).guard
            && self.is_defined(guard)
        {
            self.unit.stats.guard_skips += 1;
            return true;
        }
        self.over_inclusion_budget(file, from)
    }

    /// An `#include` among the arguments of a macro. As in GCC, the file is read, and its
    /// end ends the arguments with an error, so its tokens up to there are lost with them.
    /// Neither it nor the headers around it are cached, since their tokens never reach the
    /// output.
    pub(crate) fn include_in_arguments(
        &mut self,
        file: FileId,
        path: PathBuf,
        dir_index: Option<usize>,
        from: Loc,
        import: bool,
    ) {
        if self.skips_inclusion(file, from, import) {
            return;
        }
        self.poison();
        self.unit.files.push(file);
        self.unit.stats.headers_read += 1;
        let system = match dir_index {
            Some(i) => i >= self.system_start,
            None => self.frames.last().is_some_and(|f| f.system),
        };
        self.push_frame(
            file,
            path,
            dir_index,
            Some(from),
            Reading { recording: false, discard: false, system },
        );
    }

    /// After an included file has been read or replayed: the parent's recorder refers to
    /// its entry and starts a new segment.
    pub(crate) fn after_child(&mut self, entry: Option<u32>, from: Option<Loc>) {
        let marks = self.marks();
        if let Some(recorder) = self.recorders.last_mut() {
            match entry {
                Some(id) => recorder.segments.push(Segment::Child { id, from }),
                None => recorder.poisoned = true,
            }
            recorder.start = marks;
        }
    }

    pub(crate) fn is_once(&mut self, file: FileId) -> bool {
        let once = self.once.contains(&file);
        if let Some(recorder) = self.recorders.last_mut()
            && !recorder.once_marks.contains(&file)
            && !recorder.once_deps.iter().any(|(f, _)| *f == file)
        {
            recorder.once_deps.push((file, once));
        }
        once
    }

    pub(crate) fn mark_once(&mut self, file: FileId) {
        self.once.insert(file);
        if let Some(recorder) = self.recorders.last_mut() {
            recorder.once_marks.insert(file);
        }
    }

    /// Marks the headers being read as not cacheable, for a reason such as `__COUNTER__`.
    pub(crate) fn poison(&mut self) {
        if let Some(recorder) = self.recorders.last_mut() {
            recorder.poisoned = true;
        }
    }

    pub(crate) fn embed_mode(&self) -> EmbedMode {
        self.config.embed
    }
}

/// `OsStr` from bytes. On Unix every byte string is a valid `OsStr`; elsewhere invalid
/// UTF-8 is replaced.
trait FromBytes {
    fn from_encoded_bytes_unchecked_safe(bytes: &[u8]) -> &std::ffi::OsStr;
}

impl FromBytes for std::ffi::OsStr {
    #[cfg(unix)]
    fn from_encoded_bytes_unchecked_safe(bytes: &[u8]) -> &std::ffi::OsStr {
        use std::os::unix::ffi::OsStrExt;
        std::ffi::OsStr::from_bytes(bytes)
    }

    #[cfg(not(unix))]
    fn from_encoded_bytes_unchecked_safe(bytes: &[u8]) -> &std::ffi::OsStr {
        std::ffi::OsStr::new(std::str::from_utf8(bytes).unwrap_or(""))
    }
}
