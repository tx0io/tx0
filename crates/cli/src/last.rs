//! The findings of the last check of a tree, so the next one can say what changed, and so
//! a finding can be found by its id without checking the whole tree.
//!
//! The record is kept next to the index of the root: a header line with a fingerprint of
//! the rest, then one JSON object per finding. It is rewritten only when its content
//! changes, so an unchanged tree costs reading one line.
//!
//! A check of part of the tree, such as a hook after an edit, does not rewrite the record:
//! it writes the entries of its part to a small second file, together with the part. The
//! entries of the record within any recorded part are replaced by those of the second file.
//! When the second file grows large, both are merged into the record. A check of the whole
//! tree replaces both.
//!
//! Findings are matched with the entries by identity, which leaves out the path, so code
//! that moved to another file keeps its status, as it keeps its id.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use std::collections::BTreeMap;

use tx0_diagnostics::{Finding, Gone, Positions, Severity, SourceTexts};
use tx0_fingerprint::Fingerprint;
use tx0_json::Writer;

use crate::check::Checked;
use crate::{within, within_sorted};

pub(crate) const HEADER: &str = "tx0 last v2 ";

/// The first line of the file with the entries of checked parts.
const PART_HEADER: &str = "tx0 last part v2";

/// Lines of the second file beyond which it is merged into the record.
const PART_LIMIT: usize = 4096;

/// A finding of a previous check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The identity of the finding, in hexadecimal.
    pub(crate) identity: String,
    pub(crate) severity: Severity,
    pub(crate) gone: Gone,
}

/// Pairs the findings of a check with the entries of the previous one that are within
/// `scope`: an entry of the same identity and path if there is one, else one of the same
/// identity in another file. Returns whether each finding was matched, and whether each
/// entry was.
pub(crate) fn matched(entries: &[Entry], findings: &[Finding], scope: &[String]) -> (Vec<bool>, Vec<bool>) {
    let mut by_identity: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, entry) in entries.iter().enumerate() {
        if within(scope, &entry.gone.path) {
            by_identity.entry(entry.identity.as_str()).or_default().push(i);
        }
    }
    let identities: Vec<String> = findings.iter().map(|f| f.identity.to_hex()).collect();
    let mut found = vec![false; findings.len()];
    let mut used = vec![false; entries.len()];
    for same_path in [true, false] {
        for (i, finding) in findings.iter().enumerate() {
            if found[i] {
                continue;
            }
            let Some(candidates) = by_identity.get(identities[i].as_str()) else { continue };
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

/// The entries of the record file alone.
fn load_base(path: &Path) -> Option<Vec<Entry>> {
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    lines.next()?.strip_prefix(HEADER)?;
    lines.map(read_entry).collect()
}

/// The checked parts and their entries.
#[derive(Debug, Default)]
struct Part {
    scope: Vec<String>,
    entries: Vec<Entry>,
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
pub(crate) fn save(path: &Path, checked: &Checked) {
    if !checked.is_partial() {
        write_record(path, &body_of(checked));
        let _ = fs::remove_file(part_path(path));
        return;
    }
    let mut covered = checked.covered();
    if covered.is_empty() {
        return;
    }
    covered.sort();
    let mut part = load_part(path).unwrap_or_default();
    part.entries.retain(|e| !within_sorted(&covered, &e.gone.path));
    part.entries.extend(entries(checked));
    part.scope.retain(|s| !within_sorted(&covered, s));
    part.scope.extend(covered);
    part.scope.sort();
    if part.entries.len() + part.scope.len() > PART_LIMIT {
        // Merged into the record, which is then complete again.
        write_record(path, &body(&merge(load_base(path).unwrap_or_default(), part)));
        let _ = fs::remove_file(part_path(path));
        return;
    }
    let mut text = format!("{PART_HEADER}\n");
    for scope in &part.scope {
        let mut w = Writer::new();
        w.string(scope);
        text.push_str("S ");
        text.push_str(&w.finish());
        text.push('\n');
    }
    for entry in &part.entries {
        text.push_str("E ");
        text.push_str(&write_entry(entry));
        text.push('\n');
    }
    let _ = crate::atomic::replace(&part_path(path), text.as_bytes(), false);
}

fn body(entries: &[Entry]) -> String {
    let mut body = String::new();
    for entry in entries {
        body.push_str(&write_entry(entry));
        body.push('\n');
    }
    body
}

/// Writes the record file with `body`, unless it already holds it.
fn write_record(path: &Path, body: &str) {
    let header = format!("{HEADER}{}", Fingerprint::of_bytes("tx0 last record v1", body.as_bytes()).to_hex());
    let current = fs::File::open(path).ok().and_then(|file| {
        let mut line = String::new();
        BufReader::new(file).read_line(&mut line).ok()?;
        Some(line)
    });
    if current.as_deref().map(str::trim_end) == Some(header.as_str()) {
        return;
    }
    // Through a file of its own: checks that run at once must not rename each other's.
    let _ = crate::atomic::replace(path, format!("{header}\n{body}").as_bytes(), false);
}

/// The record of a check of the whole tree, written straight from its findings.
fn body_of(checked: &Checked) -> String {
    // A line is about 250 bytes; reserving them at once spares the copies of a growing
    // buffer, which for a million findings is a quarter of a gigabyte each time.
    let mut body = String::with_capacity(checked.all.len() * 256);
    let mut digits = [0u8; 64];
    let sources = checked.sources();
    let mut index: Option<(&str, Option<Positions<'_>>)> = None;
    for (finding, id) in checked.all.iter().zip(&checked.ids) {
        if index.as_ref().is_none_or(|(path, _)| *path != finding.path) {
            index = Some((&finding.path, sources.positions(&finding.path)));
        }
        let (line, column) = index
            .as_ref()
            .and_then(|(_, p)| p.as_ref())
            .map_or((0, 0), |positions| positions.line_column(finding.span.start));
        let mut w = Writer::appending(std::mem::take(&mut body));
        w.begin_object()
            .field("identity", finding.identity.hex_into(&mut digits))
            .field("id", id)
            .field("severity", finding.severity.as_str())
            .field("rule", &finding.rule)
            .field("path", &finding.path);
        w.field_number("line", u64::from(line) + 1).field_number("column", u64::from(column) + 1);
        w.field("message", &finding.message).end_object();
        body = w.finish();
        body.push('\n');
    }
    body
}

/// A recorded finding found by its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) identity: String,
    pub(crate) id: String,
    pub(crate) path: String,
}

/// The one recorded finding that an id given as input names, by the rules of
/// [`tx0_diagnostics::resolve_id`]; `None` when there is no record or the id names no single
/// recorded finding.
///
/// Ids are taken from the lines without decoding them; only the line found is decoded, so
/// this costs one pass over the bytes of the record.
pub(crate) fn find(path: &Path, input: &str) -> Option<Found> {
    let part = load_part(path);
    let text = fs::read_to_string(path).ok();
    // Candidates: the lines of the record outside the checked parts, then the parts' entries.
    let mut lines: Vec<&str> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    if let Some(text) = &text {
        let mut all = text.lines();
        all.next()?.strip_prefix(HEADER)?;
        for line in all {
            let id = id_of(line)?;
            let file = path_of(line)?;
            if part.as_ref().is_some_and(|p| p.covers(file)) {
                continue;
            }
            lines.push(line);
            ids.push(id.to_owned());
        }
    }
    let recorded = lines.len();
    if let Some(part) = &part {
        ids.extend(part.entries.iter().map(|e| e.gone.id.clone()));
    }
    let at = tx0_diagnostics::resolve_id(input, &ids).ok()?;
    let entry =
        if at < recorded { read_entry(lines[at])? } else { part?.entries.into_iter().nth(at - recorded)? };
    Some(Found { identity: entry.identity, id: entry.gone.id, path: entry.gone.path })
}

/// The value of a string field of a record line as written by [`write_entry`], whose ids
/// and paths come before any text that could contain the field's name.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!(",\"{name}\":\"");
    let start = line.find(&marker)? + marker.len();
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

fn entries(checked: &Checked) -> Vec<Entry> {
    let sources = checked.sources();
    let mut current: Option<(&str, Option<Positions<'_>>)> = None;
    checked
        .all
        .iter()
        .zip(&checked.ids)
        .map(|(finding, id)| {
            if current.as_ref().is_none_or(|(path, ..)| *path != finding.path) {
                current = Some((&finding.path, sources.positions(&finding.path)));
            }
            let position = current.as_ref().and_then(|(_, p)| p.as_ref()).map_or(
                tx0_diagnostics::Position { line: 0, column_utf8: 0, column_utf16: 0 },
                |positions| positions.position(finding.span.start),
            );
            Entry {
                identity: finding.identity.to_hex(),
                severity: finding.severity,
                gone: Gone {
                    id: id.clone(),
                    rule: finding.rule.clone(),
                    path: finding.path.clone(),
                    line: position.line + 1,
                    column: position.column_utf8 + 1,
                    message: finding.message.clone(),
                },
            }
        })
        .collect()
}

fn write_entry(entry: &Entry) -> String {
    let mut w = Writer::new();
    w.begin_object()
        .field("identity", &entry.identity)
        .field("id", &entry.gone.id)
        .field("severity", entry.severity.as_str())
        .field("rule", &entry.gone.rule)
        .field("path", &entry.gone.path);
    w.field_number("line", entry.gone.line.into()).field_number("column", entry.gone.column.into());
    w.field("message", &entry.gone.message).end_object();
    w.finish()
}

fn read_entry(line: &str) -> Option<Entry> {
    let value = tx0_json::parse(line).ok()?;
    let text = |key: &str| value.get(key)?.as_str().map(str::to_owned);
    let number = |key: &str| u32::try_from(value.get(key)?.as_u64()?).ok();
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
            line: number("line")?,
            column: number("column")?,
            message: text("message")?,
        },
    })
}
