//! Output formats. Every format writes findings in the order of [`sort_findings`], so the
//! same findings always give the same bytes.
//!
//! [`sort_findings`]: crate::sort_findings

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::json::Writer;
use crate::{Finding, LineIndex, Position, Span};

/// Source texts by path, for excerpts and line numbers.
pub type Sources<'a> = BTreeMap<&'a str, &'a str>;

const TAB_WIDTH: usize = 4;

struct Located<'a> {
    text: &'a str,
    index: LineIndex,
}

fn locate<'a>(sources: &Sources<'a>, cache: &mut BTreeMap<&'a str, Located<'a>>, path: &str) -> Option<()> {
    let (&key, &text) = sources.get_key_value(path)?;
    cache.entry(key).or_insert_with(|| Located { text, index: LineIndex::new(text) });
    Some(())
}

fn position(cache: &BTreeMap<&str, Located<'_>>, path: &str, offset: u32) -> Position {
    cache
        .get(path)
        .map_or(Position { line: 0, column_utf8: 0, column_utf16: 0 }, |l| l.index.position(l.text, offset))
}

/// The format people read: a header, the location, the line with the problem underlined,
/// labels, notes and the fix.
///
/// ```text
/// warning[tx0/go:unchecked-error]: the error returned by Close is ignored
///   --> server/conn.go:12:5
///    |
/// 12 |     conn.Close()
///    |     ^^^^^^^^^^^^ returns an error
///    |
///    = note: a failed close can lose buffered writes
///    = fix (safe): check the error
/// ```
#[must_use]
pub fn human(findings: &[Finding], sources: &Sources<'_>) -> String {
    let mut cache = BTreeMap::new();
    let mut out = String::new();
    for finding in findings {
        locate(sources, &mut cache, &finding.path);
        let start = position(&cache, &finding.path, finding.span.start);
        let _ = writeln!(out, "{}[{}]: {}", finding.severity, finding.rule, finding.message);
        let lines = std::iter::once((finding.span, ""))
            .chain(finding.labels.iter().map(|l| (l.span, l.message.as_str())));
        let excerpts: Vec<(u32, String, String)> = lines
            .filter_map(|(span, message)| excerpt(cache.get(finding.path.as_str())?, span, message))
            .collect();
        let gutter = excerpts.iter().map(|(line, ..)| (line + 1).to_string().len()).max().unwrap_or(1);
        let pad = " ".repeat(gutter);
        let _ = writeln!(out, "{pad}--> {}:{}:{}", finding.path, start.line + 1, start.column_utf8 + 1);
        if !excerpts.is_empty() {
            let _ = writeln!(out, "{pad} |");
            for (line, text, marker) in &excerpts {
                let _ = writeln!(out, "{:>gutter$} | {text}", line + 1);
                let _ = writeln!(out, "{pad} | {marker}");
            }
        }
        if !finding.notes.is_empty() || finding.fix.is_some() {
            let _ = writeln!(out, "{pad} |");
        }
        for note in &finding.notes {
            let _ = writeln!(out, "{pad} = note: {note}");
        }
        if let Some(fix) = &finding.fix {
            let _ = writeln!(out, "{pad} = fix ({}): {}", fix.applicability.as_str(), fix.description);
        }
        out.push('\n');
    }
    out
}

/// One excerpt: the line number, the line with tabs expanded, and the marker line below it.
/// A span over several lines is underlined to the end of its first line.
fn excerpt(located: &Located<'_>, span: Span, message: &str) -> Option<(u32, String, String)> {
    let start = located.index.position(located.text, span.start);
    let (line_start, line_end) = located.index.line_range(start.line)?;
    let line = located.text.get(line_start as usize..line_end as usize)?;
    let line = line.strip_suffix('\r').unwrap_or(line);
    let from = (span.start - line_start) as usize;
    let to = (span.end.min(line_start + u32::try_from(line.len()).ok()?) - line_start) as usize;
    let width = |s: &str| s.chars().map(|c| if c == '\t' { TAB_WIDTH } else { 1 }).sum::<usize>();
    let indent = width(line.get(..from)?);
    let carets = width(line.get(from..to.max(from))?).max(1);
    let mut marker = format!("{}{}", " ".repeat(indent), "^".repeat(carets));
    if !message.is_empty() {
        marker.push(' ');
        marker.push_str(message);
    }
    Some((start.line, line.replace('\t', &" ".repeat(TAB_WIDTH)), marker))
}

/// One JSON object per line and finding, with byte offsets and one-based lines and columns
/// (columns in UTF-8 bytes).
#[must_use]
pub fn json_lines(findings: &[Finding], sources: &Sources<'_>) -> String {
    let mut cache = BTreeMap::new();
    let mut out = String::new();
    for finding in findings {
        locate(sources, &mut cache, &finding.path);
        let mut w = Writer::new();
        w.begin_object();
        w.field("rule", &finding.rule)
            .field("severity", finding.severity.as_str())
            .field("path", &finding.path);
        w.field("message", &finding.message).field("identity", &finding.identity.to_hex());
        write_range(&mut w, "range", &cache, &finding.path, finding.span);
        w.key("labels").begin_array();
        for label in &finding.labels {
            w.begin_object().field("message", &label.message);
            write_range(&mut w, "range", &cache, &finding.path, label.span);
            w.end_object();
        }
        w.end_array();
        w.key("notes").begin_array();
        for note in &finding.notes {
            w.string(note);
        }
        w.end_array();
        w.key("fix");
        match &finding.fix {
            None => {
                w.null();
            }
            Some(fix) => {
                w.begin_object()
                    .field("description", &fix.description)
                    .field("applicability", fix.applicability.as_str());
                w.key("edits").begin_array();
                for edit in &fix.edits {
                    w.begin_object();
                    write_range(&mut w, "range", &cache, &finding.path, edit.span);
                    w.field("replacement", &edit.replacement).end_object();
                }
                w.end_array().end_object();
            }
        }
        w.end_object();
        out.push_str(&w.finish());
        out.push('\n');
    }
    out
}

fn write_range(w: &mut Writer, key: &str, cache: &BTreeMap<&str, Located<'_>>, path: &str, span: Span) {
    let (start, end) = (position(cache, path, span.start), position(cache, path, span.end));
    w.key(key).begin_object();
    w.field_number("start_offset", span.start.into()).field_number("end_offset", span.end.into());
    w.field_number("start_line", u64::from(start.line) + 1)
        .field_number("start_column", u64::from(start.column_utf8) + 1);
    w.field_number("end_line", u64::from(end.line) + 1)
        .field_number("end_column", u64::from(end.column_utf8) + 1);
    w.end_object();
}

/// SARIF 2.1.0, with columns in UTF-16 code units as SARIF expects by default. The identity
/// of each finding is given as a partial fingerprint, so code scanning services can track
/// findings across commits.
#[must_use]
pub fn sarif(findings: &[Finding], sources: &Sources<'_>, tool_version: &str) -> String {
    let mut cache = BTreeMap::new();
    let rules: std::collections::BTreeSet<&str> = findings.iter().map(|f| f.rule.as_str()).collect();
    let mut w = Writer::new();
    w.begin_object();
    w.field("$schema", "https://json.schemastore.org/sarif-2.1.0.json").field("version", "2.1.0");
    w.key("runs").begin_array().begin_object();
    w.key("tool").begin_object().key("driver").begin_object();
    w.field("name", "tx0").field("version", tool_version);
    w.key("rules").begin_array();
    for rule in &rules {
        w.begin_object().field("id", rule).end_object();
    }
    w.end_array().end_object().end_object();
    w.field("columnKind", "utf16CodeUnits");
    w.key("results").begin_array();
    for finding in findings {
        locate(sources, &mut cache, &finding.path);
        let level = match finding.severity {
            crate::Severity::Error => "error",
            crate::Severity::Warning => "warning",
            crate::Severity::Note => "note",
        };
        w.begin_object().field("ruleId", &finding.rule).field("level", level);
        w.key("message").begin_object().field("text", &finding.message).end_object();
        w.key("locations").begin_array().begin_object();
        sarif_location(&mut w, &cache, &finding.path, finding.span);
        w.end_object().end_array();
        if !finding.labels.is_empty() {
            w.key("relatedLocations").begin_array();
            for label in &finding.labels {
                w.begin_object();
                sarif_location(&mut w, &cache, &finding.path, label.span);
                w.key("message").begin_object().field("text", &label.message).end_object();
                w.end_object();
            }
            w.end_array();
        }
        w.key("partialFingerprints").begin_object().field("tx0/v1", &finding.identity.to_hex()).end_object();
        if let Some(fix) = &finding.fix {
            w.key("fixes").begin_array().begin_object();
            w.key("description").begin_object().field("text", &fix.description).end_object();
            w.key("artifactChanges").begin_array().begin_object();
            w.key("artifactLocation").begin_object().field("uri", &finding.path).end_object();
            w.key("replacements").begin_array();
            for edit in &fix.edits {
                w.begin_object();
                w.key("deletedRegion");
                sarif_region(&mut w, &cache, &finding.path, edit.span);
                w.key("insertedContent").begin_object().field("text", &edit.replacement).end_object();
                w.end_object();
            }
            w.end_array().end_object().end_array().end_object().end_array();
        }
        w.end_object();
    }
    w.end_array().end_object().end_array().end_object();
    w.finish()
}

fn sarif_location(w: &mut Writer, cache: &BTreeMap<&str, Located<'_>>, path: &str, span: Span) {
    w.key("physicalLocation").begin_object();
    w.key("artifactLocation").begin_object().field("uri", path).end_object();
    w.key("region");
    sarif_region(w, cache, path, span);
    w.end_object();
}

fn sarif_region(w: &mut Writer, cache: &BTreeMap<&str, Located<'_>>, path: &str, span: Span) {
    let (start, end) = (position(cache, path, span.start), position(cache, path, span.end));
    w.begin_object();
    w.field_number("startLine", u64::from(start.line) + 1)
        .field_number("startColumn", u64::from(start.column_utf16) + 1);
    w.field_number("endLine", u64::from(end.line) + 1)
        .field_number("endColumn", u64::from(end.column_utf16) + 1);
    w.field_number("byteOffset", span.start.into()).field_number("byteLength", span.len().into());
    w.end_object();
}
