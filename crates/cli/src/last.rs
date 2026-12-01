//! The findings of the last check of a tree, so the next one can say what changed, so a
//! finding can be found by its id without checking the whole tree, and so `tx0 push` can
//! send them.
//!
//! The record is kept next to the index of the root: a header line with a fingerprint of
//! the rest, a line that says which tool and configuration made it and, after a check of
//! the whole tree, the tree it was made from, then one finding per line as `tx0 check
//! --format json` writes it. It is rewritten only when its content changes, so an unchanged
//! tree costs reading one line.
//!
//! A check of part of the tree, such as a hook after an edit, does not rewrite the record:
//! it writes the entries of its part to a small second file, together with the part. The
//! entries of the record within any recorded part are replaced by those of the second file.
//! When the second file grows large, both are merged into the record. A check of the whole
//! tree replaces both.
//!
//! The record holds at most [`RECORD_FINDINGS`] findings and [`RECORD_BYTES`] bytes. A check
//! with more leaves no record, and removes the one before, which would be out of date: the
//! next `--delta` then has nothing to compare with, and ids are found by checking again.
//! `--no-cache` neither reads nor writes analyses, and leaves the record as it is.
//!
//! Findings are matched with the entries by identity, which leaves out the path, so code
//! that moved to another file keeps its status, as it keeps its id.

use std::fs;
use std::io::{BufRead, BufReader, Write as _};
use std::path::{Path, PathBuf};

use std::collections::HashMap;

use tx0_diagnostics::{Finding, Gone, Severity};
use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_json::Writer;

use crate::check::Checked;
use crate::{within, within_sorted};

pub(crate) const HEADER: &str = "tx0 last v3 ";

/// The first line of the file with the entries of checked parts.
const PART_HEADER: &str = "tx0 last part v3";

/// Lines of the second file beyond which it is merged into the record.
const PART_LIMIT: usize = 4096;

/// The most findings a record holds; a check with more writes none. Generated trees can
/// have millions, whose record would take gigabytes on disk and in memory.
pub(crate) const RECORD_FINDINGS: usize = 1_000_000;

/// The most bytes the lines of a record take; a check whose lines take more writes none.
const RECORD_BYTES: usize = 512 << 20;

/// A finding of a previous check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The identity of the finding, in hexadecimal.
    pub(crate) identity: String,
    pub(crate) severity: Severity,
    pub(crate) gone: Gone,
    /// The finding as one line of `tx0 check --format json`.
    pub(crate) json: String,
}

/// The configuration a check ran with: its digest, and in words what chose it over the
/// project configuration.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Source {
    /// See [`crate::check::Tree::config_digest`].
    pub(crate) config: String,
    /// See [`crate::check::Tree::selection`]: empty for the project configuration; `None`
    /// in records written before it was recorded.
    pub(crate) selection: Option<String>,
}

impl Source {
    pub(crate) fn new(config: &str, selection: &str) -> Self {
        Self { config: config.to_owned(), selection: Some(selection.to_owned()) }
    }
}

/// What made a record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Made {
    pub(crate) tool: String,
    /// The digest of the configuration, see [`crate::check::Tree::config_digest`].
    pub(crate) config: String,
    /// The configurations of the checks whose findings the record holds: one after a check of
    /// the whole tree, more when parts checked with others were merged into it.
    pub(crate) sources: Vec<Source>,
    /// The root fingerprint and file count of the tree the findings were made from, when they
    /// are those of the whole tree at that moment.
    pub(crate) tree: Option<(String, u64)>,
}

/// Pairs the findings of a check with the entries of the previous one that are within
/// `scope`: an entry of the same identity and path if there is one, else one of the same
/// identity in another file. Returns whether each finding was matched, and whether each
/// entry was.
pub(crate) fn matched(entries: &[Entry], findings: &[Finding], scope: &[String]) -> (Vec<bool>, Vec<bool>) {
    // Keyed by the fingerprint itself: the record's hex is parsed once per entry rather than
    // every finding's identity written out as hex. `from_hex` accepts exactly what `to_hex`
    // writes, so the same entries match.
    let mut by_identity: HashMap<Fingerprint, Vec<usize>> = HashMap::with_capacity(entries.len());
    for (i, entry) in entries.iter().enumerate() {
        if within(scope, &entry.gone.path)
            && let Some(identity) = Fingerprint::from_hex(&entry.identity)
        {
            by_identity.entry(identity).or_default().push(i);
        }
    }
    let mut found = vec![false; findings.len()];
    let mut used = vec![false; entries.len()];
    for same_path in [true, false] {
        for (i, finding) in findings.iter().enumerate() {
            if found[i] {
                continue;
            }
            let Some(candidates) = by_identity.get(&finding.identity) else { continue };
            let free = candidates
                .iter()
                .copied()
                .find(|&e| !used[e] && (!same_path || entries[e].gone.path == finding.path));
            if let Some(e) = free {
                used[e] = true;
                found[i] = true;
            }
        }
    }
    (found, used)
}

/// The file with the entries of checked parts, next to the record at `path`.
pub(crate) fn part_path(path: &Path) -> PathBuf {
    path.with_extension("part")
}

/// The recorded findings, or `None` when there is no readable record.
pub(crate) fn load(path: &Path) -> Option<Vec<Entry>> {
    let base = load_base(path);
    match load_part(path) {
        None => base,
        Some(part) => Some(merge(base.unwrap_or_default(), part)),
    }
}

/// The record with what made it. With entries of checked parts, the findings are no longer
/// those of one tree, so no tree is given.
pub(crate) fn load_record(path: &Path) -> Option<(Made, Vec<Entry>)> {
    let (mut made, base) = load_made_base(path)?;
    match load_part(path) {
        None => Some((made, base)),
        Some(part) => {
            made.tree = None;
            Some((made, merge(base, part)))
        }
    }
}

/// The entries of the record file alone.
fn load_base(path: &Path) -> Option<Vec<Entry>> {
    load_made_base(path).map(|(_, entries)| entries)
}

fn load_made_base(path: &Path) -> Option<(Made, Vec<Entry>)> {
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    lines.next()?.strip_prefix(HEADER)?;
    let made = read_made(lines.next()?)?;
    Some((made, lines.map(read_entry).collect::<Option<_>>()?))
}

/// The checked parts and their entries.
#[derive(Debug, Default)]
struct Part {
    scope: Vec<String>,
    entries: Vec<Entry>,
    /// The configurations of the checks that wrote the entries.
    sources: Vec<Source>,
}

impl Part {
    /// Whether a path lies in a checked part. The scope is sorted, so this is a binary
    /// search per directory of the path rather than a scan of up to [`PART_LIMIT`] scopes
    /// for each entry of the record.
    fn covers(&self, path: &str) -> bool {
        !self.scope.is_empty() && within_sorted(&self.scope, path)
    }
}

fn load_part(path: &Path) -> Option<Part> {
    let text = fs::read_to_string(part_path(path)).ok()?;
    let mut lines = text.lines();
    if lines.next()? != PART_HEADER {
        return None;
    }
    let mut part = Part::default();
    for line in lines {
        if let Some(scope) = line.strip_prefix("S ") {
            part.scope.push(tx0_json::parse(scope).ok()?.as_str()?.to_owned());
        } else if let Some(source) = line.strip_prefix("C ") {
            part.sources.push(read_source(&tx0_json::parse(source).ok()?)?);
        } else {
            part.entries.push(read_entry(line.strip_prefix("E ")?)?);
        }
    }
    // Written sorted; sorted again in case the file was written otherwise.
    part.scope.sort();
    Some(part)
}

/// The record with the entries of the checked parts in place of its own, in the order of a
/// record that was merged.
fn merge(base: Vec<Entry>, part: Part) -> Vec<Entry> {
    let mut entries: Vec<Entry> = base.into_iter().filter(|e| !part.covers(&e.gone.path)).collect();
    entries.extend(part.entries);
    sort_entries(&mut entries);
    entries
}

fn sort_entries(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        (&a.gone.path, a.gone.line, a.gone.column, &a.gone.rule, &a.identity).cmp(&(
            &b.gone.path,
            b.gone.line,
            b.gone.column,
            &b.gone.rule,
            &b.identity,
        ))
    });
}

/// Records the findings of a check, merged with the record when only part of the tree was
/// checked. The record only helps later checks, so failing to write it is not an error.
/// `lines`, when given, are the entries of a check of the whole tree as [`body_of`] writes
/// them, already written for the report.
///
/// A check of part of the tree replaces the entries of the files it covered, except those
/// of rules it did not run there (`runs` says which ran): a hook with one profile and a
/// check with another then leave the findings of both, so that an id one of them showed is
/// still found, and still found ambiguous when another file has the same finding.
pub(crate) fn save(
    path: &Path,
    checked: &Checked,
    source: &Source,
    lines: Option<&[String]>,
    runs: &(dyn Fn(&str, &str) -> bool + Sync),
) {
    let config = source.config.as_str();
    if checked.all.len() > RECORD_FINDINGS {
        forget(path);
        return;
    }
    if !checked.is_partial() {
        let tree = checked
            .tree
            .map(|(root, files)| (format!("b3:{}", root.to_hex()), u64::try_from(files).unwrap_or(u64::MAX)));
        let made = Made {
            tool: env!("CARGO_PKG_VERSION").to_owned(),
            config: config.to_owned(),
            sources: vec![source.clone()],
            tree,
        };
        match lines {
            Some(lines) => write_record(path, &made, lines),
            None => write_record(path, &made, &body_of(checked)),
        }
        // There is often no part to remove.
        let _ = fs::remove_file(part_path(path));
        return;
    }
    let mut covered = checked.covered();
    if covered.is_empty() {
        return;
    }
    covered.sort();
    let mut part = load_part(path).unwrap_or_default();
    // The entries of the record for covered files that no part replaced yet, of rules this
    // check did not run; the part takes them over.
    let kept_from_record: Vec<Entry> = fs::read_to_string(path)
        .ok()
        .map(|text| {
            text.lines()
                .skip(2)
                .filter(|line| {
                    path_of(line).is_some_and(|file| within_sorted(&covered, file) && !part.covers(file))
                })
                .filter_map(read_entry)
                .filter(|e| !runs(&e.gone.path, &e.gone.rule))
                .collect()
        })
        .unwrap_or_default();
    part.entries.retain(|e| !within_sorted(&covered, &e.gone.path) || !runs(&e.gone.path, &e.gone.rule));
    part.entries.extend(kept_from_record);
    part.entries.extend(entries(checked));
    part.scope.retain(|s| !within_sorted(&covered, s));
    part.scope.extend(covered);
    part.scope.sort();
    add_source(&mut part.sources, source);
    if part.entries.len() + part.scope.len() > PART_LIMIT {
        // Merged into the record, which is then complete again, with findings of every
        // configuration the record and the parts were made with.
        let (mut sources, base) = match load_made_base(path) {
            Some((made, base)) => (made.sources, base),
            None => (Vec::new(), Vec::new()),
        };
        for source in &part.sources {
            add_source(&mut sources, source);
        }
        let made = Made {
            tool: env!("CARGO_PKG_VERSION").to_owned(),
            config: config.to_owned(),
            sources,
            tree: None,
        };
        write_record(path, &made, &[body(&merge(base, part))]);
        // A part left behind is merged again by the next check.
        let _ = fs::remove_file(part_path(path));
        return;
    }
    let mut text = format!("{PART_HEADER}\n");
    for source in &part.sources {
        text.push_str("C ");
        text.push_str(&write_source(source));
        text.push('\n');
    }
    for scope in &part.scope {
        let mut w = Writer::new();
        w.string(scope);
        text.push_str("S ");
        text.push_str(&w.finish());
        text.push('\n');
    }
    for entry in &part.entries {
        text.push_str("E ");
        text.push_str(&entry.json);
        text.push('\n');
    }
    // The record only lets the next check say what changed; a check that cannot write it
    // still reports its findings.
    let _ = crate::atomic::replace(&part_path(path), text.as_bytes(), false);
}

/// Removes the record and the file of parts.
fn forget(path: &Path) {
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(part_path(path));
}

fn body(entries: &[Entry]) -> String {
    let mut body = String::new();
    for entry in entries {
        body.push_str(&entry.json);
        body.push('\n');
    }
    body
}

/// Writes the record file with `entries`, unless it already holds them. The entries of a
/// large tree run to hundreds of megabytes: they are hashed and written where they are,
/// without being copied behind the header first.
fn write_record<S: AsRef<str>>(path: &Path, made: &Made, entries: &[S]) {
    write_record_within(path, made, entries, RECORD_BYTES);
}

/// [`write_record`] with at most `limit` bytes of lines.
fn write_record_within<S: AsRef<str>>(path: &Path, made: &Made, entries: &[S], limit: usize) {
    if entries.iter().map(|piece| piece.as_ref().len()).sum::<usize>() > limit {
        forget(path);
        return;
    }
    let made = write_made(made);
    let mut hasher = StableHasher::new("tx0 last record v1");
    hasher.write_raw(made.as_bytes());
    hasher.write_raw(b"\n");
    for piece in entries {
        hasher.write_raw(piece.as_ref().as_bytes());
    }
    let header = format!("{HEADER}{}", hasher.finish().to_hex());
    let current = fs::File::open(path).ok().and_then(|file| {
        let mut line = String::new();
        BufReader::new(file).read_line(&mut line).ok()?;
        Some(line)
    });
    if current.as_deref().map(str::trim_end) == Some(header.as_str()) {
        return;
    }
    // Through a file of its own: checks that run at once must not rename each other's. A
    // record that cannot be written costs only the comparison of the next check.
    let _ = crate::atomic::replace_with(path, false, |file| {
        file.write_all(format!("{header}\n{made}\n").as_bytes())?;
        for piece in entries {
            file.write_all(piece.as_ref().as_bytes())?;
        }
        Ok(())
    });
}

/// The entries of a check of the whole tree, written straight from its findings.
fn body_of(checked: &Checked) -> Vec<String> {
    json_pieces(checked)
}

/// Findings in one piece of [`json_pieces`]: enough that a thread's start costs little
/// against writing them.
const PIECE: usize = 8192;

/// The findings and ids of `checked` as lines of JSON, as [`tx0_diagnostics::json_lines`]
/// writes them, in pieces that follow each other, written on all cores: the lines of a large
/// tree take as long to write as the rest of a check after an edit.
pub(crate) fn json_pieces(checked: &Checked) -> Vec<String> {
    pieces(&checked.all, &checked.ids, &checked.sources(), PIECE)
}

/// Writes the lines of [`json_pieces`] to `out`, rendering a batch of pieces at a time on all
/// cores, so that only one batch is held at once.
pub(crate) fn write_json_batches(out: &mut dyn std::fmt::Write, checked: &Checked) -> std::fmt::Result {
    let sources = checked.sources();
    let n = checked.all.len();
    if checked.ids.len() != n {
        return out.write_str(&tx0_diagnostics::json_lines(&checked.all, &checked.ids, None, &sources));
    }
    let batch = PIECE * tx0_parallel::threads().max(1);
    let mut start = 0;
    while start < n {
        let end = (start + batch).min(n);
        for piece in pieces(&checked.all[start..end], &checked.ids[start..end], &sources, PIECE) {
            out.write_str(&piece)?;
        }
        start = end;
    }
    Ok(())
}

fn pieces(
    all: &[tx0_diagnostics::Finding],
    ids: &[String],
    sources: &(dyn tx0_diagnostics::SourceTexts + Sync),
    size: usize,
) -> Vec<String> {
    let n = all.len();
    if n <= size || ids.len() != n {
        return vec![tx0_diagnostics::json_lines(all, ids, None, sources)];
    }
    let findings: Vec<&tx0_diagnostics::Finding> = all.iter().collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let starts: Vec<usize> = (0..n).step_by(size).collect();
    let pieces = tx0_parallel::try_map(&starts, tx0_parallel::threads(), |&start| {
        let range = start..(start + size).min(n);
        let mut piece = String::with_capacity(range.len() * tx0_diagnostics::JSON_LINE_GUESS);
        // Writing to a string does not fail.
        let _ = tx0_diagnostics::write_json_lines(
            &mut piece,
            &findings[range.clone()],
            &ids[range],
            None,
            sources,
        );
        Ok::<_, std::convert::Infallible>(piece)
    });
    match pieces {
        Ok(pieces) => pieces,
        Err(never) => match never {},
    }
}

/// A recorded finding found by its id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) identity: String,
    pub(crate) id: String,
    pub(crate) path: String,
    pub(crate) rule: String,
}

/// The one recorded finding that an id given as input names, by the rules of
/// [`tx0_diagnostics::resolve_id_in`]; `None` when there is no record or the id names no single
/// recorded finding.
///
/// The record and its parts come from checks of different scopes, so the ids they hold need
/// not be those of one report: the same code in two files has the short id in a check of
/// either file alone and longer ones in a check of both. The ids of the entries that can
/// match are therefore worked out again from their identities and paths, as one check of
/// all recorded findings would give them, and an id that names several copies names none.
///
/// Ids are taken from the lines without decoding them; only the lines that start like the
/// input are decoded, so this costs one pass over the bytes of the record.
pub(crate) fn find(path: &Path, input: &str) -> Option<Found> {
    match candidates(path, input)?.as_mut_slice() {
        [one] => Some(std::mem::take(one)),
        _ => None,
    }
}

/// The recorded findings that an id given as input names: the one it names, or every one an
/// ambiguous id matches, as [`find`] works out their ids. `None` when there is no record.
pub(crate) fn candidates(path: &Path, input: &str) -> Option<Vec<Found>> {
    let key = tx0_diagnostics::id_key(input)?;
    let part = load_part(path);
    let text = fs::read_to_string(path).ok();
    // Candidates: the lines of the record outside the checked parts, then the parts' entries.
    let mut entries: Vec<Entry> = Vec::new();
    if let Some(text) = &text {
        let mut all = text.lines();
        all.next()?.strip_prefix(HEADER)?;
        all.next()?;
        for line in all {
            let id = id_of(line)?;
            let file = path_of(line)?;
            if !id.starts_with(&key) || part.as_ref().is_some_and(|p| p.covers(file)) {
                continue;
            }
            entries.push(read_entry(line)?);
        }
    }
    if let Some(part) = part {
        entries.extend(part.entries.into_iter().filter(|e| e.gone.id.starts_with(&key)));
    }
    sort_entries(&mut entries);
    let identities =
        entries.iter().map(|e| Fingerprint::from_hex(&e.identity)).collect::<Option<Vec<_>>>()?;
    let hashes: Vec<Fingerprint> = identities.iter().map(|&i| tx0_diagnostics::id_hash(i)).collect();
    let paths: Vec<&str> = entries.iter().map(|e| e.gone.path.as_str()).collect();
    let ids = tx0_diagnostics::ids_of_hashes(&hashes, &paths);
    let named: Vec<usize> = match tx0_diagnostics::resolve_id_in(input, &ids, |i| (identities[i], paths[i])) {
        Ok(at) => vec![at],
        Err(tx0_diagnostics::IdError::Ambiguous(_, several)) => {
            several.iter().filter_map(|id| ids.iter().position(|i| i == id)).collect()
        }
        Err(_) => Vec::new(),
    };
    let found = |at: usize| {
        let entry = &entries[at];
        Found {
            identity: entry.identity.clone(),
            id: ids[at].clone(),
            path: entry.gone.path.clone(),
            rule: entry.gone.rule.clone(),
        }
    };
    Some(named.into_iter().map(found).collect())
}

/// A recorded finding in a file that a check of part of the tree did not look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Copy {
    pub(crate) identity: Fingerprint,
    pub(crate) path: String,
    pub(crate) rule: String,
}

/// The recorded findings outside the files a partial check covered whose identity is that
/// of one of its `findings`: copies of them that the check does not see, but whose ids it
/// must regard, so that it gives each copy the id a check of the whole tree gives it.
///
/// One pass over the bytes of the record; only lines with one of the identities are decoded.
pub(crate) fn copies_outside(path: &Path, findings: &[Finding], covered: impl Fn(&str) -> bool) -> Vec<Copy> {
    let wanted: std::collections::HashSet<String> = findings.iter().map(|f| f.identity.to_hex()).collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let part = load_part(path);
    let mut copies: Vec<Copy> = Vec::new();
    let mut take = |identity: &str, file: &str, rule: &str| {
        if wanted.contains(identity)
            && !covered(file)
            && let Some(identity) = Fingerprint::from_hex(identity)
        {
            copies.push(Copy { identity, path: file.to_owned(), rule: rule.to_owned() });
        }
    };
    if let Ok(text) = fs::read_to_string(path) {
        let mut lines = text.lines();
        if lines.next().is_some_and(|l| l.starts_with(HEADER)) && lines.next().is_some() {
            for line in lines {
                let (Some(identity), Some(file)) = (field(line, "identity"), path_of(line)) else { continue };
                if !wanted.contains(identity) || part.as_ref().is_some_and(|p| p.covers(file)) {
                    continue;
                }
                if let Some(rule) = field(line, "rule") {
                    take(identity, file, rule);
                }
            }
        }
    }
    if let Some(part) = &part {
        for entry in &part.entries {
            take(&entry.identity, &entry.gone.path, &entry.gone.rule);
        }
    }
    copies.sort_by(|a, b| (&a.path, a.identity).cmp(&(&b.path, b.identity)));
    copies.dedup_by(|a, b| a.path == b.path && a.identity == b.identity);
    copies
}

/// The value of a string field of a record line as `tx0 check --format json` writes it,
/// whose ids and paths come before any text that could contain the field's name.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!("\"{name}\":\"");
    let at =
        line.match_indices(&marker).find(|(i, _)| *i > 0 && matches!(line.as_bytes()[i - 1], b'{' | b','))?.0;
    let start = at + marker.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    // An escaped character means the value must be decoded.
    (!rest[..end].contains('\\')).then(|| &rest[..end])
}

fn id_of(line: &str) -> Option<&str> {
    field(line, "id")
}

fn path_of(line: &str) -> Option<&str> {
    field(line, "path")
}

/// The findings of a check as entries.
pub(crate) fn entries(checked: &Checked) -> Vec<Entry> {
    let lines = tx0_diagnostics::json_lines(&checked.all, &checked.ids, None, &checked.sources());
    lines.lines().filter_map(read_entry).collect()
}

fn write_made(made: &Made) -> String {
    let mut w = Writer::new();
    w.begin_object().field("tool", &made.tool).field("config", &made.config);
    if let Some((root, files)) = &made.tree {
        w.field("tree", root).field_number("files", *files);
    }
    w.end_object();
    let mut line = w.finish();
    // Written as raw JSON after the fields above, so that the line reads as before for
    // those fields.
    if !made.sources.is_empty() {
        line.pop();
        line.push_str(",\"sources\":[");
        let sources: Vec<String> = made.sources.iter().map(write_source).collect();
        line.push_str(&sources.join(","));
        line.push_str("]}");
    }
    line
}

fn read_made(line: &str) -> Option<Made> {
    let value = tx0_json::parse(line).ok()?;
    let text = |key: &str| value.get(key)?.as_str().map(str::to_owned);
    let tree = text("tree").and_then(|root| Some((root, value.get("files")?.as_u64()?)));
    let config = text("config")?;
    // Records from before the sources name only the digest.
    let sources = match value.get("sources").and_then(tx0_json::Value::as_array) {
        Some(items) => items.iter().map(read_source).collect::<Option<Vec<_>>>()?,
        None => vec![Source { config: config.clone(), selection: None }],
    };
    Some(Made { tool: text("tool")?, config, sources, tree })
}

fn write_source(source: &Source) -> String {
    let mut w = Writer::new();
    w.begin_object().field("config", &source.config);
    if let Some(selection) = &source.selection {
        w.field("selection", selection);
    }
    w.end_object();
    w.finish()
}

fn read_source(value: &tx0_json::Value) -> Option<Source> {
    Some(Source {
        config: value.get("config")?.as_str()?.to_owned(),
        selection: value.get("selection").and_then(tx0_json::Value::as_str).map(str::to_owned),
    })
}

fn add_source(sources: &mut Vec<Source>, source: &Source) {
    if !sources.contains(source) {
        sources.push(source.clone());
        sources.sort();
    }
}

/// The configurations the recorded findings were made with, or `None` when there is no
/// readable record: the record's and those of the checked parts since.
pub(crate) fn sources(path: &Path) -> Option<Vec<Source>> {
    let base = load_made_base(path).map(|(made, _)| made.sources);
    let part = load_part(path).map(|part| part.sources);
    if base.is_none() && part.is_none() {
        return None;
    }
    let mut all = base.unwrap_or_default();
    for source in part.unwrap_or_default() {
        add_source(&mut all, &source);
    }
    Some(all)
}

fn read_entry(line: &str) -> Option<Entry> {
    let value = tx0_json::parse(line).ok()?;
    let text = |key: &str| value.get(key)?.as_str().map(str::to_owned);
    // Entries of another identity scheme cannot be matched; records from before the field
    // have the first.
    let version = value.get("identity_version").map_or(Some(1), tx0_json::Value::as_u64)?;
    if version != tx0_diagnostics::IDENTITY_VERSION {
        return None;
    }
    let range = value.get("range")?;
    let number = |key: &str| u32::try_from(range.get(key)?.as_u64()?).ok();
    let severity = match value.get("severity")?.as_str()? {
        "error" => Severity::Error,
        "warning" => Severity::Warning,
        "note" => Severity::Note,
        _ => return None,
    };
    Some(Entry {
        identity: text("identity")?,
        severity,
        gone: Gone {
            id: text("id")?,
            rule: text("rule")?,
            path: text("path")?,
            line: number("start_line")?,
            column: number("start_column")?,
            message: text("message")?,
        },
        json: line.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use tx0_diagnostics::{Finding, Severity, Span};

    /// Lines beyond the limit leave no record, and take the one before away, which would no
    /// longer be that of the last check.
    #[test]
    fn a_record_too_large_is_not_written_and_the_old_one_goes() {
        let dir = tx0_testkit::TempDir::new();
        let path = dir.path().join("last");
        let made = super::Made { tool: "t".into(), config: "c".into(), sources: Vec::new(), tree: None };
        super::write_record_within(&path, &made, &["a\n", "b\n"], 4);
        assert!(path.exists());
        std::fs::write(super::part_path(&path), "part").unwrap();
        super::write_record_within(&path, &made, &["a\n", "bb\n"], 4);
        assert!(!path.exists() && !super::part_path(&path).exists());
    }
    /// What made a record reads back as written, and records from before the sources read as
    /// made with an unknown selection.
    #[test]
    fn the_sources_of_a_record_read_back() {
        let made = super::Made {
            tool: "t".into(),
            config: "c".into(),
            sources: vec![super::Source::new("c", ""), super::Source::new("d", "--profile ci")],
            tree: Some(("b3:00".into(), 3)),
        };
        let line = super::write_made(&made);
        assert!(
            line.starts_with("{\"tool\":\"t\",\"config\":\"c\",\"tree\":\"b3:00\",\"files\":3,"),
            "{line}"
        );
        assert_eq!(super::read_made(&line), Some(made));
        let old = super::read_made("{\"tool\":\"t\",\"config\":\"c\"}").unwrap();
        assert_eq!(old.sources, [super::Source { config: "c".into(), selection: None }]);
    }

    use tx0_fingerprint::Fingerprint;

    #[test]
    fn json_lines_written_in_pieces_are_the_lines_written_at_once() {
        let texts = ["a\nbb\nccc\n", "x\u{e9}y\n\nz\n"];
        let paths = ["a.go", "b.go"];
        let mut all = Vec::new();
        for (p, path) in paths.iter().enumerate() {
            for i in 0..7u32 {
                all.push(Finding {
                    rule: "tx0/go:r".to_owned(),
                    severity: Severity::Warning,
                    path: (*path).to_owned(),
                    span: Span { start: i % 5, end: i % 5 + 1 },
                    message: format!("m \"{p}\" {i}"),
                    labels: Vec::new(),
                    notes: vec![format!("n{i}")],
                    fix: None,
                    identity: Fingerprint::of_bytes(
                        "test",
                        &[u8::try_from(p).unwrap(), u8::try_from(i).unwrap()],
                    ),
                });
            }
        }
        let ids: Vec<String> = (0..all.len()).map(|i| format!("id{i}")).collect();
        let sources: tx0_diagnostics::Sources<'_> = paths.iter().copied().zip(texts).collect();
        let whole = tx0_diagnostics::json_lines(&all, &ids, None, &sources);
        for size in [1, 3, 7, 13, 100] {
            assert_eq!(super::pieces(&all, &ids, &sources, size).concat(), whole, "pieces of {size}");
        }
    }

    #[test]
    fn entries_of_another_identity_scheme_are_not_read() {
        let line = r#"{"id":"X","rule":"tx0/go:r","severity":"warning","path":"a.go","message":"m","identity":"ab","identity_version":1,"range":{"start_offset":0,"end_offset":1,"start_line":1,"start_column":1,"end_line":1,"end_column":2},"labels":[],"notes":[],"fix":null}"#;
        assert!(super::read_entry(line).is_some());
        assert!(
            super::read_entry(&line.replace(r#","identity_version":1"#, "")).is_some(),
            "from before the field"
        );
        assert!(
            super::read_entry(&line.replace(r#""identity_version":1"#, r#""identity_version":2"#)).is_none()
        );
    }
}
