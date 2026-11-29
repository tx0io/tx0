//! Duplicated code across a tree, as a measure and as `duplicate-code` findings.
//!
//! The fingerprints of each file are cached by its content and the minimum length of runs,
//! so after a change only the changed files are fingerprinted again. Token streams are read
//! only for files that share a fingerprint with another file.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io;

use tx0_config::matches_any;
use tx0_diagnostics::{Finding, LineIndex, Severity, Span, identity};
use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_metrics::clones::{self, Options};
use tx0_metrics::{TokenStream, cache};

use crate::{Measured, Project, hundredths};

/// The rule id of findings of duplicated code.
pub const DUPLICATE_RULE: &str = "tx0/core:duplicate-code";

/// Where one copy of a duplicated run is.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Location {
    pub path: String,
    pub first_line: u32,
    pub last_line: u32,
}

/// A run of code that occurs twice: `copy` repeats `original`, which comes first in the
/// order of paths and positions.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Duplicate {
    pub copy: Location,
    pub original: Location,
    pub tokens: u32,
    /// The same for every copy of the same run.
    pub hash: u64,
}

/// The duplicated lines of one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicatedFile {
    pub path: String,
    /// Sorted line numbers.
    pub lines: Vec<u32>,
}

/// What the search found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Duplication {
    /// Sorted by the copy's path and line.
    pub duplicates: Vec<Duplicate>,
    /// Files with duplicated lines, sorted by path.
    pub files: Vec<DuplicatedFile>,
    /// Lines of code of the files that were searched.
    pub code: u64,
    /// Of those, lines that are part of a duplicated run.
    pub duplicated: u64,
    pub options: Options,
}

impl Duplication {
    /// The share of duplicated lines of code, in hundredths of a percent.
    #[must_use]
    pub fn density(&self) -> u64 {
        hundredths(self.duplicated, self.code)
    }

    /// The duplicated lines of a file.
    #[must_use]
    pub fn lines_of(&self, path: &str) -> &[u32] {
        self.files
            .binary_search_by(|f| f.path.as_str().cmp(path))
            .map_or(&[], |i| self.files[i].lines.as_slice())
    }
}

impl Project<'_> {
    /// Searches the measured files for duplicated code, leaving out the paths that
    /// `[duplicates]` excludes.
    ///
    /// # Errors
    ///
    /// If a file has to be read again and cannot be.
    pub fn duplication(&self, measured: &Measured) -> io::Result<Duplication> {
        let config = &self.config.duplicates;
        let options = Options { min_tokens: config.min_tokens, min_lines: config.min_lines };
        let files: Vec<&crate::MeasuredFile> =
            measured.files.iter().filter(|f| !matches_any(&config.exclude, &f.path)).collect();
        // The result for the same files with the same contents is cached as a whole.
        let key = self.result_key(&files, options);
        if let Some(cache) = self.cache
            && let Some(found) = cache.get(key).ok().flatten().and_then(|b| decode(&b, &files, options))
        {
            return Ok(found);
        }
        let prints =
            tx0_parallel::try_map(&files, self.threads, |file| self.fingerprints(file, options.min_tokens))?;
        let refs: Vec<&[(u64, u32)]> = prints.iter().map(Vec::as_slice).collect();
        let candidates = clones::candidates(&refs);
        let needed: BTreeSet<u32> = candidates.iter().flat_map(|&(a, _, b, _)| [a, b]).collect();
        let needed: Vec<u32> = needed.into_iter().collect();
        let loaded = tx0_parallel::try_map(&needed, self.threads, |&i| {
            self.tokens(&files[i as usize].path, &files[i as usize].content)
        })?;
        let mut streams: Vec<Option<TokenStream>> = vec![None; files.len()];
        for (i, stream) in needed.iter().zip(loaded) {
            streams[*i as usize] = stream;
        }
        let found = clones::extend(&candidates, &streams, options);
        let mut out = Duplication {
            code: files.iter().map(|f| u64::from(f.metrics.code)).sum(),
            options,
            ..Duplication::default()
        };
        let places = clones::places_by_file(&found, files.len());
        for &i in &needed {
            let Some(stream) = &streams[i as usize] else { continue };
            let lines = clones::duplicated_lines(&places[i as usize], stream);
            if !lines.is_empty() {
                out.duplicated += lines.len() as u64;
                out.files.push(DuplicatedFile { path: files[i as usize].path.clone(), lines });
            }
        }
        let location = |p: clones::Place| Location {
            path: files[p.file as usize].path.clone(),
            first_line: p.first_line,
            last_line: p.last_line,
        };
        out.duplicates = found
            .iter()
            .map(|c| Duplicate {
                copy: location(c.copy),
                original: location(c.original),
                tokens: c.tokens(),
                hash: c.hash,
            })
            .collect();
        out.duplicates.sort();
        if let Some(cache) = self.cache {
            cache.offer(key, &encode(&out, &files));
            cache.offer_sync();
        }
        Ok(out)
    }

    fn result_key(&self, files: &[&crate::MeasuredFile], options: Options) -> Fingerprint {
        let mut hasher = StableHasher::new("tx0 duplication v2");
        hasher.write(self.build);
        hasher.write(&options.min_tokens);
        hasher.write(&options.min_lines);
        hasher.write(&files.len());
        for file in files {
            let version = self.pack(&file.path).map_or(0, |p| p.language.version);
            hasher.write(&file.path);
            hasher.write(file.language);
            hasher.write(&version);
            hasher.write(&file.content);
        }
        hasher.finish()
    }

    fn fingerprints(&self, file: &crate::MeasuredFile, min_tokens: u32) -> io::Result<Vec<(u64, u32)>> {
        let Some(pack) = self.pack(&file.path) else { return Ok(Vec::new()) };
        let key = cache::fingerprints_key(self.build, pack.language, &file.content, min_tokens);
        if let Some(cache) = self.cache
            && let Some(prints) =
                cache.get(key).ok().flatten().as_deref().and_then(clones::decode_fingerprints)
        {
            return Ok(prints);
        }
        let Some(tokens) = self.tokens(&file.path, &file.content)? else { return Ok(Vec::new()) };
        let prints = clones::fingerprints(&tokens.hashes, min_tokens);
        if let Some(cache) = self.cache {
            cache.offer(key, &clones::encode_fingerprints(&prints));
        }
        Ok(prints)
    }
}

/// The duplicates as findings on their copies, at `severity`, reading the files of the
/// copies from `root` to place them. Copies within `scope` only.
#[must_use]
pub fn findings(
    duplication: &Duplication,
    root: &std::path::Path,
    severity: Severity,
    scope: &[String],
) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut text: Option<(&str, String, LineIndex)> = None;
    // The number of earlier copies of the same run in the same file, by path and hash.
    let mut seen: HashMap<(&str, u64), u32> = HashMap::new();
    for d in &duplication.duplicates {
        if !crate::within(scope, &d.copy.path) {
            continue;
        }
        if text.as_ref().is_none_or(|(path, _, _)| *path != d.copy.path) {
            text = fs::read_to_string(root.join(&d.copy.path)).ok().map(|c| {
                let lines = LineIndex::new(&c);
                (d.copy.path.as_str(), c, lines)
            });
        }
        let Some((_, content, lines)) = &text else { continue };
        let span = line_span(content, lines, d.copy.first_line);
        let count = seen.entry((d.copy.path.as_str(), d.hash)).or_insert(0);
        let occurrence = *count;
        *count += 1;
        let other = if d.original.path == d.copy.path {
            "earlier in this file".to_owned()
        } else {
            format!("in {}", d.original.path)
        };
        out.push(Finding {
            rule: DUPLICATE_RULE.to_owned(),
            severity,
            path: d.copy.path.clone(),
            span,
            message: format!(
                "lines {}-{} repeat lines {}-{} {other}",
                d.copy.first_line, d.copy.last_line, d.original.first_line, d.original.last_line
            ),
            labels: Vec::new(),
            notes: vec![format!(
                "{} tokens are the same; keep the code in one place and use it from both",
                d.tokens
            )],
            fix: None,
            identity: identity(DUPLICATE_RULE, "", &format!("{:016x}", d.hash), occurrence),
        });
    }
    tx0_diagnostics::sort_findings(&mut out);
    out
}

/// The span of the text of a 1-based line, without its indentation; past the last line, the
/// last line. `lines` indexes `text`, so finding the line is a binary search rather than a
/// scan from the start of the file for each duplicate.
fn line_span(text: &str, lines: &LineIndex, line: u32) -> Span {
    let line = line.saturating_sub(1).min(lines.line_count() - 1);
    let (start, end) = lines.line_range(line).unwrap_or((0, 0));
    let content = &text[start as usize..end as usize];
    let indent = content.len() - content.trim_start().len();
    let to_u32 = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    Span::new(start + to_u32(indent), end.max(start + to_u32(indent)))
}

fn put(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(u8::try_from(n & 0x7f).unwrap_or(0) | 0x80);
        n >>= 7;
    }
    out.push(u8::try_from(n).unwrap_or(0));
}

fn take(bytes: &mut &[u8]) -> Option<u64> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        n |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(n);
        }
    }
    None
}

/// The result with paths as positions in `files`.
fn encode(d: &Duplication, files: &[&crate::MeasuredFile]) -> Vec<u8> {
    let index = |path: &str| files.binary_search_by(|f| f.path.as_str().cmp(path)).unwrap_or(0) as u64;
    let mut out = Vec::new();
    put(&mut out, d.code);
    put(&mut out, d.duplicated);
    put(&mut out, d.duplicates.len() as u64);
    for dup in &d.duplicates {
        for l in [&dup.copy, &dup.original] {
            put(&mut out, index(&l.path));
            put(&mut out, l.first_line.into());
            put(&mut out, (l.last_line - l.first_line).into());
        }
        put(&mut out, dup.tokens.into());
        out.extend_from_slice(&dup.hash.to_le_bytes());
    }
    put(&mut out, d.files.len() as u64);
    for f in &d.files {
        put(&mut out, index(&f.path));
        put(&mut out, f.lines.len() as u64);
        let mut previous = 0;
        for &line in &f.lines {
            put(&mut out, (line - previous).into());
            previous = line;
        }
    }
    out
}

fn decode(mut bytes: &[u8], files: &[&crate::MeasuredFile], options: Options) -> Option<Duplication> {
    let b = &mut bytes;
    let small = |b: &mut &[u8]| u32::try_from(take(b)?).ok();
    let path = |b: &mut &[u8]| Some(files.get(usize::try_from(take(b)?).ok()?)?.path.clone());
    let mut d = Duplication { code: take(b)?, duplicated: take(b)?, options, ..Duplication::default() };
    for _ in 0..take(b)? {
        let mut place = || {
            let path = path(b)?;
            let first_line = small(b)?;
            Some(Location { path, first_line, last_line: first_line.checked_add(small(b)?)? })
        };
        let (copy, original) = (place()?, place()?);
        let tokens = small(b)?;
        let (hash, rest) = b.split_first_chunk::<8>()?;
        *b = rest;
        d.duplicates.push(Duplicate { copy, original, tokens, hash: u64::from_le_bytes(*hash) });
    }
    for _ in 0..take(b)? {
        let path = path(b)?;
        let count = usize::try_from(take(b)?).ok()?;
        let mut lines = Vec::with_capacity(count.min(b.len()));
        let mut line = 0u32;
        for _ in 0..count {
            line = line.checked_add(small(b)?)?;
            lines.push(line);
        }
        d.files.push(DuplicatedFile { path, lines });
    }
    b.is_empty().then_some(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The span of a line found by walking from the start of the text, line by line.
    fn walked(text: &str, line: u32) -> Span {
        let mut start = 0;
        for _ in 1..line {
            match text[start..].find('\n') {
                Some(i) => start += i + 1,
                None => break,
            }
        }
        let end = text[start..].find('\n').map_or(text.len(), |i| start + i);
        let indent = text[start..end].len() - text[start..end].trim_start().len();
        let to_u32 = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        Span::new(to_u32(start + indent), to_u32(end.max(start + indent)))
    }

    #[test]
    fn line_spans_from_the_index_are_those_of_a_walk_through_the_text() {
        tx0_testkit::check("line spans", 500, |g| {
            let text = g.string_of(0..=60, "ab \t\r\n\n");
            let lines = LineIndex::new(&text);
            for line in 0..=lines.line_count() + 2 {
                assert_eq!(line_span(&text, &lines, line), walked(&text, line), "{text:?} line {line}");
            }
        });
    }
}
