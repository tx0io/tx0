//! The findings of the last check of a tree, so the next one can say what changed.
//!
//! The record is kept next to the index of the root: a header line with a fingerprint of
//! the rest, then one JSON object per finding. It is rewritten only when its content
//! changes, so an unchanged tree costs reading one line. A check of part of the tree
//! replaces the entries of that part and keeps the others.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

use tx0_diagnostics::{Finding, Gone, Positions, Severity, SourceTexts, finding_fingerprint};
use tx0_fingerprint::Fingerprint;
use tx0_json::Writer;

use crate::check::Checked;
use crate::within;

const HEADER: &str = "tx0 last v1 ";

/// A finding of a previous check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The full fingerprint the finding's id is a prefix of.
    pub(crate) key: String,
    pub(crate) severity: Severity,
    pub(crate) gone: Gone,
}

/// The key under which a finding is recorded.
pub(crate) fn key(finding: &Finding) -> String {
    finding_fingerprint(&finding.path, finding.identity).to_hex()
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
    let body = if checked.scope.is_empty() { body_of(checked) } else { merged_body(path, checked) };
    let header = format!("{HEADER}{}", Fingerprint::of_bytes("tx0 last record v1", body.as_bytes()).to_hex());
    let current = fs::File::open(path).ok().and_then(|file| {
        let mut line = String::new();
        BufReader::new(file).read_line(&mut line).ok()?;
        Some(line)
    });
    if current.as_deref().map(str::trim_end) == Some(header.as_str()) {
        return;
    }
    let _ = crate::replace_file(path, format!("{header}\n{body}").as_bytes());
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
            .field("key", &key(finding))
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
    entries.extend(old.into_iter().filter(|e| !within(&checked.scope, &e.gone.path)));
    entries.sort_by(|a, b| {
        (&a.gone.path, a.gone.line, a.gone.column, &a.gone.rule, &a.key).cmp(&(
            &b.gone.path,
            b.gone.line,
            b.gone.column,
            &b.gone.rule,
            &b.key,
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
                key: key(finding),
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
        .field("key", &entry.key)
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
        key: text("key")?,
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
