//! The findings of the last check of a tree, so the next one can say what changed and
//! `tx0 push` can send them.
//!
//! The record is kept next to the index of the root: a header line with a fingerprint of
//! the rest, a line that says which tool and configuration made it and, after a check of
//! the whole tree, the tree it was made from, then one finding per line as `tx0 check
//! --format json` writes it. It is rewritten only when its content changes, so an unchanged
//! tree costs reading one line. A check of part of the tree replaces the entries of that
//! part and keeps the others.
//!
//! Findings are matched with the entries by identity, which leaves out the path, so code
//! that moved to another file keeps its status, as it keeps its id.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

use std::collections::BTreeMap;

use tx0_diagnostics::{Finding, Gone, Severity};
use tx0_fingerprint::Fingerprint;
use tx0_json::Writer;

use crate::check::Checked;
use crate::within;

const HEADER: &str = "tx0 last v3 ";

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

/// What made a record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Made {
    pub(crate) tool: String,
    /// The digest of the configuration, see [`crate::check::Tree::config_digest`].
    pub(crate) config: String,
    /// The root fingerprint and file count of the tree the findings were made from, when they
    /// are those of the whole tree at that moment.
    pub(crate) tree: Option<(String, u64)>,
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
    load_record(path).map(|(_, entries)| entries)
}

/// The record with what made it.
pub(crate) fn load_record(path: &Path) -> Option<(Made, Vec<Entry>)> {
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    lines.next()?.strip_prefix(HEADER)?;
    let made = read_made(lines.next()?)?;
    Some((made, lines.map(read_entry).collect::<Option<_>>()?))
}

/// Records the findings of a check, merged with the record when the check had a scope.
/// The record only helps later checks, so failing to write it is not an error.
pub(crate) fn save(path: &Path, checked: &Checked, config: &str) {
    let mut entries: Vec<Entry> = entries(checked);
    let mut tree = checked
        .tree
        .filter(|_| !checked.is_partial())
        .map(|(root, files)| (format!("b3:{}", root.to_hex()), u64::try_from(files).unwrap_or(u64::MAX)));
    if checked.is_partial() {
        let (old_made, old) = load_record(path).map_or((None, Vec::new()), |(m, e)| (Some(m), e));
        let before: Vec<String> = old.iter().map(|e| e.json.clone()).collect();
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
        // A part checked again with the same findings leaves the record of the whole tree as
        // it was. Whether that tree is still the current one is for its reader to decide.
        let mut after: Vec<&str> = entries.iter().map(|e| e.json.as_str()).collect();
        let mut before: Vec<&str> = before.iter().map(String::as_str).collect();
        after.sort_unstable();
        before.sort_unstable();
        let same = before == after;
        if let Some(made) =
            old_made.filter(|m| same && m.config == config && m.tool == env!("CARGO_PKG_VERSION"))
        {
            tree = made.tree;
        }
    }
    let made = Made { tool: env!("CARGO_PKG_VERSION").to_owned(), config: config.to_owned(), tree };
    let mut body = write_made(&made);
    body.push('\n');
    for entry in &entries {
        body.push_str(&entry.json);
        body.push('\n');
    }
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
    w.finish()
}

fn read_made(line: &str) -> Option<Made> {
    let value = tx0_json::parse(line).ok()?;
    let text = |key: &str| value.get(key)?.as_str().map(str::to_owned);
    let tree = text("tree").and_then(|root| Some((root, value.get("files")?.as_u64()?)));
    Some(Made { tool: text("tool")?, config: text("config")?, tree })
}

fn read_entry(line: &str) -> Option<Entry> {
    let value = tx0_json::parse(line).ok()?;
    let text = |key: &str| value.get(key)?.as_str().map(str::to_owned);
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
