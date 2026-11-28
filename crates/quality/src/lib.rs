//! Metrics, duplication, coverage and the quality gate of a tree, with their reports.
//!
//! Measures of each file come from the cache when `tx0 check` or an earlier report has
//! taken them, and are taken here otherwise: the file is parsed once and its metrics and
//! token stream are stored apart, under the fingerprint of its content. A report of a tree
//! that has not changed therefore reads only small cache entries.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use tx0_config::Config;
use tx0_fingerprint::Fingerprint;
use tx0_index::Entry;
use tx0_metrics::{FileMetrics, TokenStream, Totals, cache};
use tx0_rule::LanguagePack;
use tx0_store::Cache;

pub mod coverage;
pub mod duplication;
pub mod gate;
pub mod json;
pub mod metrics_report;

/// The files of a tree and what is needed to measure them.
#[derive(Clone, Copy, Debug)]
pub struct Project<'a> {
    pub root: &'a Path,
    /// The files of the tree, sorted by path.
    pub files: &'a [Entry],
    pub config: &'a Config,
    pub packs: &'a [LanguagePack],
    pub cache: Option<&'a Cache>,
    /// Identifies the build of the tool in cache keys; see [`tx0_metrics::cache`].
    pub build: &'a str,
    pub threads: usize,
}

/// The measured files of a tree, sorted by path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Measured {
    pub files: Vec<MeasuredFile>,
    /// Files that say they were generated, which are not measured.
    pub generated: usize,
    /// Files that are not valid UTF-8.
    pub unreadable: Vec<String>,
    /// Files whose measures came from the cache.
    pub cached: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasuredFile {
    pub path: String,
    pub language: &'static str,
    pub content: Fingerprint,
    pub metrics: FileMetrics,
}

impl Measured {
    #[must_use]
    pub fn totals(&self) -> Totals {
        let mut totals = Totals::default();
        for file in &self.files {
            totals.add(&file.metrics);
        }
        totals
    }

    #[must_use]
    pub fn file(&self, path: &str) -> Option<&MeasuredFile> {
        self.files.binary_search_by(|f| f.path.as_str().cmp(path)).ok().map(|i| &self.files[i])
    }
}

enum Outcome {
    Measured { file: MeasuredFile, cached: bool },
    Generated,
    Unreadable(String),
}

impl Project<'_> {
    /// The pack of a file that is measured, or `None` for files no pack handles and files
    /// the configuration excludes.
    #[must_use]
    pub fn pack(&self, path: &str) -> Option<&LanguagePack> {
        if self.config.excludes(path) {
            return None;
        }
        self.packs.iter().find(|p| p.handles(path))
    }

    /// Measures the files within `scope` (all for an empty scope).
    ///
    /// # Errors
    ///
    /// If a file cannot be read.
    pub fn measure(&self, scope: &[String]) -> io::Result<Measured> {
        let files: Vec<&Entry> =
            self.files.iter().filter(|e| within(scope, &e.path) && self.pack(&e.path).is_some()).collect();
        let outcomes = parallel(&files, self.threads, |entry| self.measure_one(entry))?;
        let mut measured = Measured::default();
        for outcome in outcomes.into_iter().flatten() {
            match outcome {
                Outcome::Measured { file, cached } => {
                    measured.cached += usize::from(cached);
                    measured.files.push(file);
                }
                Outcome::Generated => measured.generated += 1,
                Outcome::Unreadable(path) => measured.unreadable.push(path),
            }
        }
        if let Some(cache) = self.cache {
            let _ = cache.sync();
        }
        Ok(measured)
    }

    fn measure_one(&self, entry: &Entry) -> io::Result<Option<Outcome>> {
        let Some(pack) = self.pack(&entry.path) else { return Ok(None) };
        let language = pack.language;
        let file = |metrics| MeasuredFile {
            path: entry.path.clone(),
            language: language.name,
            content: entry.content,
            metrics,
        };
        if let Some(cache) = self.cache {
            let found = cache.get(cache::metrics_key(self.build, language, &entry.content)).ok().flatten();
            if let Some(metrics) = found.as_deref().and_then(cache::decode_metrics) {
                return Ok(Some(Outcome::Measured { file: file(metrics), cached: true }));
            }
            if cache.contains(cache::skipped_key(self.build, language, &entry.content)) {
                return Ok(Some(Outcome::Generated));
            }
        }
        Ok(match self.parse(pack, entry)? {
            Parsed::Measures(measures) => {
                Some(Outcome::Measured { file: file(measures.metrics), cached: false })
            }
            Parsed::Generated => Some(Outcome::Generated),
            Parsed::Unreadable => Some(Outcome::Unreadable(entry.path.clone())),
            Parsed::Gone => None,
        })
    }

    /// Reads, parses and measures a file, and stores its measures.
    fn parse(&self, pack: &LanguagePack, entry: &Entry) -> io::Result<Parsed> {
        let bytes = match fs::read(self.root.join(&entry.path)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Parsed::Gone),
            Err(error) => return Err(error),
        };
        let Ok(text) = String::from_utf8(bytes) else { return Ok(Parsed::Unreadable) };
        if (pack.generated)(&text) {
            if let Some(cache) = self.cache {
                let _ = cache.insert(cache::skipped_key(self.build, pack.language, &entry.content), b"");
            }
            return Ok(Parsed::Generated);
        }
        let tree = (pack.parse)(text.as_bytes());
        let measures = tx0_metrics::measure(&tree, &pack.symbol);
        if let Some(cache) = self.cache {
            for (key, bytes) in cache::entries(self.build, pack.language, &entry.content, &measures) {
                let _ = cache.insert(key, &bytes);
            }
        }
        Ok(Parsed::Measures(measures))
    }

    /// The token stream of a measured file, from the cache or measured again.
    ///
    /// # Errors
    ///
    /// If the file cannot be read.
    pub fn tokens(&self, path: &str, content: &Fingerprint) -> io::Result<Option<TokenStream>> {
        let Some(pack) = self.pack(path) else { return Ok(None) };
        if let Some(cache) = self.cache
            && let Some(tokens) = cache
                .get(cache::tokens_key(self.build, pack.language, content))
                .ok()
                .flatten()
                .as_deref()
                .and_then(cache::decode_tokens)
        {
            return Ok(Some(tokens));
        }
        let Ok(found) = self.files.binary_search_by(|e| e.path.as_str().cmp(path)) else { return Ok(None) };
        let entry = &self.files[found];
        Ok(match self.parse(pack, entry)? {
            Parsed::Measures(measures) => Some(measures.tokens),
            _ => None,
        })
    }
}

enum Parsed {
    Measures(tx0_metrics::FileMeasures),
    Generated,
    Unreadable,
    Gone,
}

/// The lines added or changed since a revision, by path: sorted, non-overlapping,
/// inclusive ranges.
pub type NewLines = std::collections::BTreeMap<String, Vec<(u32, u32)>>;

/// Whether `line` is in one of `ranges`, which are sorted and do not overlap.
#[must_use]
pub fn contains(ranges: &[(u32, u32)], line: u32) -> bool {
    let i = ranges.partition_point(|&(_, end)| end < line);
    ranges.get(i).is_some_and(|&(start, _)| start <= line)
}

/// Whether `path` is one of `scope` or below one of them; an empty scope holds everything.
#[must_use]
pub fn within(scope: &[String], path: &str) -> bool {
    scope.is_empty()
        || scope.iter().any(|s| {
            path == s
                || (path.len() > s.len() && path.starts_with(s.as_str()) && path.as_bytes()[s.len()] == b'/')
        })
}

/// `f` applied to every item on up to `threads` threads, with the results in the order of
/// the items.
pub(crate) fn parallel<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    f: impl Fn(&T) -> io::Result<R> + Sync,
) -> io::Result<Vec<R>> {
    let next = AtomicUsize::new(0);
    let threads = threads.clamp(1, items.len().max(1));
    let parts: Vec<io::Result<Vec<(usize, R)>>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else { return Ok(done) };
                        done.push((i, f(item)?));
                    }
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("measuring threads do not panic")).collect()
    });
    let mut all = Vec::with_capacity(items.len());
    for part in parts {
        all.extend(part?);
    }
    all.sort_by_key(|(i, _)| *i);
    Ok(all.into_iter().map(|(_, r)| r).collect())
}

/// A share in hundredths of a percent, rounded down, so reports and gates never depend on
/// how floating point numbers are printed.
#[must_use]
pub fn hundredths(part: u64, whole: u64) -> u64 {
    if whole == 0 {
        0
    } else {
        u64::try_from(u128::from(part) * 10_000 / u128::from(whole)).unwrap_or(u64::MAX)
    }
}

/// A share in hundredths of a percent as text, such as `12.5%`.
#[must_use]
pub fn percent(hundredths: u64) -> String {
    let (whole, rest) = (hundredths / 100, hundredths % 100);
    match rest {
        0 => format!("{whole}%"),
        r if r % 10 == 0 => format!("{whole}.{}%", r / 10),
        r => format!("{whole}.{r:02}%"),
    }
}

#[cfg(test)]
mod tests {
    use super::{hundredths, percent, within};

    #[test]
    fn shares_are_rounded_down_and_printed_without_trailing_zeros() {
        assert_eq!(hundredths(1, 3), 3333);
        assert_eq!(hundredths(0, 0), 0);
        assert_eq!(hundredths(u64::MAX, u64::MAX), 10_000);
        assert_eq!(percent(3333), "33.33%");
        assert_eq!(percent(1250), "12.5%");
        assert_eq!(percent(10_000), "100%");
        assert_eq!(percent(5), "0.05%");
    }

    #[test]
    fn scopes_hold_paths_below_them() {
        assert!(within(&[], "a/b"));
        assert!(within(&["a".into()], "a/b"));
        assert!(!within(&["a".into()], "ab/c"));
        assert!(within(&["a/b".into()], "a/b"));
    }
}
