//! The findings of the last check of a tree, so the next one can say what changed.
//!
//! The record is kept next to the index of the root: a header line with a fingerprint of
//! the rest, then one JSON object per finding. It is rewritten only when its content
//! changes, so an unchanged tree costs reading one line. A check of part of the tree
//! replaces the entries of that part and keeps the others.
//!
//! Findings are matched with the entries by identity, which leaves out the path, so code
//! that moved to another file keeps its status, as it keeps its id.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

use std::collections::BTreeMap;

use tx0_diagnostics::{Finding, Gone, Positions, Severity, SourceTexts};
use tx0_fingerprint::Fingerprint;
use tx0_json::Writer;

use crate::check::Checked;
use crate::within;

const HEADER: &str = "tx0 last v2 ";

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

/// The recorded findings, or `None` when there is no readable record.
pub(crate) fn load(path: &Path) -> Option<Vec<Entry>> {
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    lines.next()?.strip_prefix(HEADER)?;
    lines.map(read_entry).collect()
}

/// Records the findings of a check, merged with the record when the check had a scope.
/// The record only helps later checks, so failing to write it is not an error.
pub(crate) fn save(path: &Path, checked: &Checked) {
    let body = if checked.is_partial() { merged_body(path, checked) } else { body_of(checked) };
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
    let mut body = String::new();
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
            .field("identity", &finding.identity.to_hex())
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

/// The record of a check of part of the tree, with the entries of the rest kept.
fn merged_body(path: &Path, checked: &Checked) -> String {
    let mut entries: Vec<Entry> = entries(checked);
    let old = load(path).unwrap_or_default();
    entries.extend(old.into_iter().filter(|e| !checked.contains_path(&e.gone.path)));
    entries.sort_by(|a, b| {
        (&a.gone.path, a.gone.line, a.gone.column, &a.gone.rule, &a.identity).cmp(&(
            &b.gone.path,
            b.gone.line,
            b.gone.column,
            &b.gone.rule,
            &b.identity,
        ))
    });
    let mut body = String::new();
    for entry in &entries {
        body.push_str(&write_entry(entry));
        body.push('\n');
    }
    body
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
