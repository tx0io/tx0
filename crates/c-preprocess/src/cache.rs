//! The cache of headers.
//!
//! What a header produces depends on its text, on where it was found, on the
//! configuration, and on the macros it looks at. While a header is read for the first
//! time, a recorder notes every macro name looked up before the header itself defines or
//! removes it, with the definition it had then, and which `#pragma once` files it asked
//! about. Together with the content fingerprint, the path and the configuration, that is
//! the key: a later inclusion where every noted macro has the same definition produces
//! the same tokens, so they are copied instead of read. Macros the header defines or
//! removes, and the files it marks as included once, are applied afterwards as its effect.
//!
//! An entry holds the header's own tokens in segments, between which the entries of the
//! headers it included are referenced rather than copied, so a header's tokens are stored
//! once however many headers include it. Macro locations inside a segment are numbered
//! from the segment's start and moved to the end of the unit's map when replayed.
//!
//! A header whose tokens depend on `__COUNTER__` is reused only where the counter has the
//! value it had, and moves it on as reading would. One that uses `__INCLUDE_LEVEL__`,
//! `__BASE_FILE__` or `#pragma push_macro` is read every time, as are the headers that
//! include it.

use std::collections::BTreeSet;
use std::sync::Arc;

use tx0_fingerprint::Fingerprint;

use crate::Diagnostic;
use crate::files::FileId;
use crate::intern::{FxMap, Sym};
use crate::macros::Macro;
use crate::map::{ARGUMENT, Entry, Expansion, LineMark};
use crate::pp::Pp;
use crate::token::{Loc, Token, small};

/// Entries kept for one key at most; beyond this, new variants are read every time.
const MAX_VARIANTS: usize = 64;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct CacheKey {
    pub(crate) content: Fingerprint,
    pub(crate) path: Sym,
    /// Index in the search path, `u32::MAX` for none.
    pub(crate) dir: u32,
    pub(crate) config: Fingerprint,
    pub(crate) system: bool,
}

#[derive(Debug)]
pub(crate) struct CacheEntry {
    /// The macros looked up, by name, with the definitions they had.
    deps: Vec<(Sym, Option<Arc<Macro>>)>,
    /// `#pragma once` files asked about, and whether they had been included.
    once_deps: Vec<(FileId, bool)>,
    /// The definitions afterwards of the macros the header defined or removed.
    effects: Vec<(Sym, Option<Arc<Macro>>)>,
    once_marks: Vec<FileId>,
    /// If the header used `__COUNTER__`: the value it needs at the start, and how far it
    /// moves it.
    counter: Option<(u64, u64)>,
    /// The headers it included, at any depth.
    files: Vec<FileId>,
    file: FileId,
    segments: Vec<Segment>,
    tokens: u64,
}

#[derive(Clone, Debug)]
pub(crate) enum Segment {
    Own(Box<Own>),
    Child { id: u32, from: Option<Loc> },
}

/// Output of a header between two of its `#include` directives.
#[derive(Clone, Debug)]
pub(crate) struct Own {
    tokens: Vec<Token>,
    /// With [`crate::Config::main_tokens_only`], which keeps no tokens: the functions the
    /// tokens declare not to return.
    noreturn: Vec<Vec<u8>>,
    entries: Vec<Entry>,
    expansions: Vec<Expansion>,
    scratch: Vec<u8>,
    line_marks: Vec<LineMark>,
    diagnostics: Vec<Diagnostic>,
    entry_base: usize,
    expansion_base: usize,
    scratch_base: usize,
}

/// Positions in the unit's output, where a segment starts.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Marks {
    tokens: usize,
    entries: usize,
    expansions: usize,
    scratch: usize,
    lines: usize,
    diagnostics: usize,
}

#[derive(Debug)]
pub(crate) struct Recorder {
    id: u32,
    key: CacheKey,
    deps: FxMap<Sym, Option<Arc<Macro>>>,
    pub(crate) touched: BTreeSet<Sym>,
    pub(crate) once_deps: Vec<(FileId, bool)>,
    pub(crate) once_marks: BTreeSet<FileId>,
    files: BTreeSet<FileId>,
    pub(crate) poisoned: bool,
    /// `__COUNTER__` was used, by the header or one it included.
    pub(crate) uses_counter: bool,
    counter_start: u64,
    pub(crate) segments: Vec<Segment>,
    pub(crate) start: Marks,
    file: FileId,
}

/// The entries of one key, and the macros whose definitions told them apart so far,
/// which a lookup compares first: most variants differ in one of a few macros.
#[derive(Debug, Default)]
struct Variants {
    ids: Vec<u32>,
    telling: Vec<Sym>,
}

/// Macros kept per key for telling variants apart.
const MAX_TELLING: usize = 16;

/// What an entry noted for `sym`, if it noted it.
fn noted(entry: &CacheEntry, sym: Sym) -> Option<&(Sym, Option<Arc<Macro>>)> {
    let at = entry.deps.binary_search_by_key(&sym, |(s, _)| *s).ok()?;
    Some(&entry.deps[at])
}

/// The cache of headers of a session.
#[derive(Debug, Default)]
pub(crate) struct Cache {
    entries: Vec<Arc<CacheEntry>>,
    by_key: FxMap<CacheKey, Variants>,
}

impl Cache {
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

fn same(a: Option<&Arc<Macro>>, b: Option<&Arc<Macro>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b) || **a == **b,
        _ => false,
    }
}

impl Pp<'_> {
    pub(crate) fn marks(&self) -> Marks {
        Marks {
            tokens: self.unit.tokens.len(),
            entries: self.unit.map.entries.len(),
            expansions: self.unit.map.expansions.len(),
            scratch: self.unit.map.scratch.len(),
            lines: self.unit.map.line_marks.len(),
            diagnostics: self.unit.diagnostics.len(),
        }
    }

    /// Ends the current segment of the header being recorded.
    pub(crate) fn close_segment(&mut self) {
        let now = self.marks();
        let Some(recorder) = self.recorders.last_mut() else { return };
        let start = recorder.start;
        recorder.start = now;
        if recorder.poisoned
            || now.tokens == start.tokens
                && now.entries == start.entries
                && now.lines == start.lines
                && now.diagnostics == start.diagnostics
                && self.skimmed_names.is_empty()
        {
            if recorder.poisoned {
                self.skimmed_names.clear();
            }
            return;
        }
        let map = &self.unit.map;
        let main_only = self.config.main_tokens_only;
        let noreturn = if main_only { std::mem::take(&mut self.skimmed_names) } else { Vec::new() };
        // Without tokens, a segment's map is never replayed either.
        let keep = !main_only;
        recorder.segments.push(Segment::Own(Box::new(Own {
            tokens: if keep { self.unit.tokens[start.tokens..].to_vec() } else { Vec::new() },
            noreturn,
            entries: if keep { map.entries[start.entries..].to_vec() } else { Vec::new() },
            expansions: if keep { map.expansions[start.expansions..].to_vec() } else { Vec::new() },
            scratch: if keep { map.scratch[start.scratch..].to_vec() } else { Vec::new() },
            line_marks: if keep { map.line_marks[start.lines..].to_vec() } else { Vec::new() },
            diagnostics: self.unit.diagnostics[start.diagnostics..].to_vec(),
            entry_base: start.entries,
            expansion_base: start.expansions,
            scratch_base: start.scratch,
        })));
    }

    pub(crate) fn start_recorder(&mut self, key: CacheKey, file: FileId) {
        let id = self.next_recorder;
        self.next_recorder += 1;
        let marks = self.marks();
        self.recorders.push(Recorder {
            id,
            key,
            deps: FxMap::default(),
            touched: BTreeSet::new(),
            once_deps: Vec::new(),
            once_marks: BTreeSet::new(),
            files: BTreeSet::new(),
            poisoned: false,
            uses_counter: false,
            counter_start: self.counter,
            segments: Vec::new(),
            start: marks,
            file,
        });
    }

    #[inline]
    pub(crate) fn record_lookup(&mut self, sym: Sym, def: Option<&Arc<Macro>>) {
        let index = sym.index();
        if index >= self.seen.len() {
            self.seen.resize(self.s.interner.len().max(index + 1), 0);
        }
        let recorder = self.recorders.last_mut().expect("a recorder");
        if self.seen[index] == recorder.id {
            return;
        }
        self.seen[index] = recorder.id;
        if !recorder.touched.contains(&sym) {
            recorder.deps.entry(sym).or_insert_with(|| def.cloned());
        }
    }

    /// Ends the recorder of the header that just ended, stores its entry and folds what
    /// it noted into the recorder of the including header.
    pub(crate) fn finish_recorder(&mut self) -> Option<u32> {
        self.close_segment();
        let recorder = self.recorders.pop().expect("a recorder");
        if recorder.poisoned {
            self.poison();
            self.unit.stats.uncacheable += 1;
            return None;
        }
        let mut deps: Vec<(Sym, Option<Arc<Macro>>)> = recorder.deps.into_iter().collect();
        deps.sort_unstable_by_key(|(sym, _)| *sym);
        let effects: Vec<(Sym, Option<Arc<Macro>>)> = recorder
            .touched
            .iter()
            .map(|&sym| (sym, self.defs.get(sym.index()).and_then(Clone::clone)))
            .collect();
        let tokens = recorder
            .segments
            .iter()
            .map(|s| match s {
                Segment::Own(own) => own.tokens.len() as u64,
                Segment::Child { id, .. } => self.s.cache.entries[*id as usize].tokens,
            })
            .sum();
        let entry = CacheEntry {
            deps,
            once_deps: recorder.once_deps,
            effects,
            once_marks: recorder.once_marks.into_iter().collect(),
            counter: recorder
                .uses_counter
                .then(|| (recorder.counter_start, self.counter - recorder.counter_start)),
            files: recorder.files.into_iter().collect(),
            file: recorder.file,
            segments: recorder.segments,
            tokens,
        };
        let cache = &mut self.s.cache;
        let variants = cache.by_key.entry(recorder.key).or_default();
        if variants.ids.len() >= MAX_VARIANTS {
            self.poison();
            return None;
        }
        // The macros on which the new entry differs from the others.
        for &other in &variants.ids {
            let other = &cache.entries[other as usize];
            let (mut i, mut j) = (0, 0);
            while i < entry.deps.len() && j < other.deps.len() && variants.telling.len() < MAX_TELLING {
                let (a, b) = (&entry.deps[i], &other.deps[j]);
                match a.0.cmp(&b.0) {
                    std::cmp::Ordering::Less => i += 1,
                    std::cmp::Ordering::Greater => j += 1,
                    std::cmp::Ordering::Equal => {
                        if !same(a.1.as_ref(), b.1.as_ref()) && !variants.telling.contains(&a.0) {
                            variants.telling.push(a.0);
                        }
                        i += 1;
                        j += 1;
                    }
                }
            }
        }
        let id = small(cache.entries.len());
        variants.ids.push(id);
        let entry = Arc::new(entry);
        self.s.cache.entries.push(entry.clone());
        self.merge_into_parent(&entry);
        Some(id)
    }

    /// Folds what an included header noted into the recorder of the including one.
    fn merge_into_parent(&mut self, entry: &CacheEntry) {
        let Some(parent) = self.recorders.last_mut() else { return };
        for (sym, def) in &entry.deps {
            if !parent.touched.contains(sym) && !parent.deps.contains_key(sym) {
                parent.deps.insert(*sym, def.clone());
            }
        }
        for (sym, _) in &entry.effects {
            parent.touched.insert(*sym);
        }
        for &(file, once) in &entry.once_deps {
            if !parent.once_marks.contains(&file) && !parent.once_deps.iter().any(|(f, _)| *f == file) {
                parent.once_deps.push((file, once));
            }
        }
        parent.once_marks.extend(entry.once_marks.iter().copied());
        parent.uses_counter |= entry.counter.is_some();
        parent.files.insert(entry.file);
        parent.files.extend(entry.files.iter().copied());
    }

    /// An entry for `key` whose noted macros all have the definitions they had.
    pub(crate) fn cache_lookup(&mut self, key: &CacheKey) -> Option<u32> {
        let variants = self.s.cache.by_key.get(key)?;
        let current = |sym: Sym| self.defs.get(sym.index()).and_then(Option::as_ref);
        'variants: for &id in &variants.ids {
            let entry = &self.s.cache.entries[id as usize];
            for &sym in &variants.telling {
                if let Some((_, def)) = noted(entry, sym)
                    && !same(current(sym), def.as_ref())
                {
                    continue 'variants;
                }
            }
            for (sym, def) in &entry.deps {
                if !same(self.defs.get(sym.index()).and_then(Option::as_ref), def.as_ref()) {
                    continue 'variants;
                }
            }
            if entry.counter.is_some_and(|(start, _)| start != self.counter) {
                continue 'variants;
            }
            for (file, once) in &entry.once_deps {
                if self.once.contains(file) != *once {
                    continue 'variants;
                }
            }
            return Some(id);
        }
        None
    }

    /// Copies an entry's output into the unit. With `apply`, also its effect on macros
    /// and on files included once.
    pub(crate) fn replay(&mut self, id: u32, from: Option<Loc>, apply: bool) {
        let entry = self.s.cache.entries[id as usize].clone();
        let start = small(self.unit.tokens.len());
        let inclusion = self.unit.map.inclusions.len();
        self.unit.map.inclusions.push(crate::map::Inclusion {
            file: entry.file,
            from,
            tokens: start..start,
            cached: true,
        });
        let discard = self.frames.last().is_some_and(|f| f.discard);
        for segment in &entry.segments {
            match segment {
                Segment::Own(own) if self.config.main_tokens_only => {
                    // Only what the header reports, and what it declares not to return.
                    self.unit.diagnostics.extend(own.diagnostics.iter().cloned());
                    for name in &own.noreturn {
                        if !self.unit.noreturn.contains(name) {
                            self.unit.noreturn.push(name.clone());
                        }
                    }
                }
                Segment::Own(own) => {
                    if !discard {
                        self.append(own);
                    }
                }
                Segment::Child { id, from } => {
                    let file = self.s.cache.entries[*id as usize].file;
                    if self.over_inclusion_budget(file, from.unwrap_or(Loc(0))) {
                        return;
                    }
                    self.replay(*id, *from, false);
                }
            }
        }
        self.unit.stats.tokens_from_cache += self.unit.tokens.len() as u64 - u64::from(start);
        self.unit.map.inclusions[inclusion].tokens.end = small(self.unit.tokens.len());
        if apply {
            // Before the effects are applied, which would hide the entry's own tests from
            // the including header's recorder.
            self.merge_into_parent(&entry);
            for (sym, def) in &entry.effects {
                self.set_macro(*sym, def.clone());
            }
            for &file in &entry.once_marks {
                self.mark_once(file);
            }
            if let Some((_, moved)) = entry.counter {
                self.counter += moved;
            }
            self.unit.files.push(entry.file);
            self.unit.files.extend(entry.files.iter().copied());
        }
    }

    fn append(&mut self, own: &Own) {
        let map = &mut self.unit.map;
        // Locations inside the segment move from where it was recorded to the end of
        // the map; they never point before the segment's start.
        let (entries, scratch) = (map.entries.len(), map.scratch.len());
        let moved = |loc: Loc| -> Loc {
            if loc.is_file() {
                loc
            } else if loc.is_scratch() {
                Loc::scratch(loc.scratch_offset() - own.scratch_base + scratch)
            } else {
                Loc::entry(loc.entry_index() - own.entry_base + entries)
            }
        };
        let expansions = map.expansions.len();
        map.entries.extend(own.entries.iter().map(|e| Entry {
            spelling: moved(e.spelling),
            expansion: small((e.expansion & !ARGUMENT) as usize - own.expansion_base + expansions)
                | (e.expansion & ARGUMENT),
        }));
        map.expansions.extend(
            own.expansions.iter().map(|x| Expansion { name: x.name, invocation: moved(x.invocation) }),
        );
        map.scratch.extend_from_slice(&own.scratch);
        map.line_marks.extend(own.line_marks.iter().map(|m| LineMark { at: moved(m.at), ..*m }));
        self.unit.tokens.extend(own.tokens.iter().map(|t| Token { loc: moved(t.loc), ..*t }));
        self.unit
            .diagnostics
            .extend(own.diagnostics.iter().map(|d| Diagnostic { loc: moved(d.loc), ..d.clone() }));
    }
}
