//! Output formats. Every format writes findings in the order of [`sort_findings`], so the
//! same findings always give the same bytes.
//!
//! [`sort_findings`]: crate::sort_findings

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::agent::Status;
use crate::{Finding, LineIndex, Position, Span};
use tx0_json::Writer;

/// Source texts by path, held in memory.
pub type Sources<'a> = BTreeMap<&'a str, &'a str>;

/// Where outputs get source texts for excerpts and line numbers. Outputs ask for each file
/// once per run of its findings and let go of it after, so a source that reads files when
/// asked holds one at a time.
pub trait SourceTexts: std::fmt::Debug {
    /// The text of `path`, or `None` if it cannot be had.
    fn text(&self, path: &str) -> Option<Cow<'_, str>>;

    /// Lines and columns of the offsets of findings in `path`, for outputs that need no
    /// excerpts. By default they come from the text; a source may know them already.
    fn positions(&self, path: &str) -> Option<Positions<'_>> {
        self.text(path).map(|text| Positions::Text { index: LineIndex::new(&text), text })
    }
}

/// Lines and columns of offsets in one file: from its text, or from a table of the offsets
/// that findings use, sorted by offset, made while the text was at hand.
#[derive(Debug)]
pub enum Positions<'a> {
    Text { text: Cow<'a, str>, index: LineIndex },
    Table(&'a [(u32, Position)]),
}

impl Positions<'_> {
    /// The position of `offset`; for an offset the table lacks, the start of the file.
    #[must_use]
    pub fn position(&self, offset: u32) -> Position {
        match self {
            Self::Text { text, index } => index.position(text, offset),
            Self::Table(table) => table
                .binary_search_by_key(&offset, |(o, _)| *o)
                .map_or(Position { line: 0, column_utf8: 0, column_utf16: 0 }, |i| table[i].1),
        }
    }

    /// Line and column in UTF-8 bytes of `offset`.
    #[must_use]
    pub fn line_column(&self, offset: u32) -> (u32, u32) {
        match self {
            Self::Text { index, .. } => index.line_column(offset),
            Self::Table(_) => {
                let p = self.position(offset);
                (p.line, p.column_utf8)
            }
        }
    }
}

/// The offsets an output may ask positions for: of the span, labels and edits of a finding.
pub fn offsets_of(finding: &Finding) -> impl Iterator<Item = u32> + '_ {
    let spans = std::iter::once(finding.span)
        .chain(finding.labels.iter().map(|l| l.span))
        .chain(finding.fix.iter().flat_map(|fix| fix.edits.iter().map(|e| e.span)));
    spans.flat_map(|span| [span.start, span.end])
}

impl SourceTexts for Sources<'_> {
    fn text(&self, path: &str) -> Option<Cow<'_, str>> {
        self.get(path).map(|text| Cow::Borrowed(*text))
    }
}

const TAB_WIDTH: usize = 4;

pub(crate) struct Located<'a> {
    pub(crate) text: Cow<'a, str>,
    pub(crate) index: LineIndex,
}

/// The text of the file whose findings are being written: findings come sorted by path, so
/// one is enough.
#[derive(Default)]
pub(crate) struct Current<'a> {
    file: Option<(String, Option<Located<'a>>)>,
}

impl<'a> Current<'a> {
    pub(crate) fn get(&self, path: &str) -> Option<&Located<'a>> {
        self.file.as_ref().filter(|(p, _)| p == path).and_then(|(_, located)| located.as_ref())
    }
}

pub(crate) fn locate<'a>(sources: &'a dyn SourceTexts, current: &mut Current<'a>, path: &str) {
    if current.file.as_ref().is_none_or(|(p, _)| p != path) {
        let located = sources.text(path).map(|text| Located { index: LineIndex::new(&text), text });
        current.file = Some((path.to_owned(), located));
    }
}

pub(crate) fn position(current: &Current<'_>, path: &str, offset: u32) -> Position {
    current
        .get(path)
        .map_or(Position { line: 0, column_utf8: 0, column_utf16: 0 }, |l| l.index.position(&l.text, offset))
}

/// What SARIF says about a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleMeta<'a> {
    pub id: &'a str,
    pub summary: &'a str,
    /// `error`, `warning` or `note`.
    pub level: &'a str,
    pub tier: &'a str,
    pub tags: &'a [String],
}

/// The format people read: a header, the location with the finding's id, the line with the
/// problem underlined, labels, notes and the fix.
///
/// ```text
/// warning[tx0/go:unchecked-error]: the error returned by Close is ignored
///   --> server/conn.go:12:5  3fa9c2e1
///    |
/// 12 |     conn.Close()
///    |     ^^^^^^^^^^^^ returns an error
///    |
///    = note: a failed close can lose buffered writes
///    = fix (safe): check the error
/// ```
#[must_use]
pub fn human(findings: &[Finding], ids: &[String], sources: &dyn SourceTexts) -> String {
    let mut cache = Current::default();
    let mut out = String::new();
    for (i, finding) in findings.iter().enumerate() {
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
        let _ = write!(out, "{pad}--> {}:{}:{}", finding.path, start.line + 1, start.column_utf8 + 1);
        match ids.get(i) {
            Some(id) => {
                let _ = writeln!(out, "  {id}");
            }
            None => out.push('\n'),
        }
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
    let start = located.index.position(&located.text, span.start);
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

/// One JSON object per line and finding, with its id, byte offsets and one-based lines and
/// columns (columns in UTF-8 bytes). With `status`, each object says whether the finding is
/// new since the previous run.
#[must_use]
pub fn json_lines(
    findings: &[Finding],
    ids: &[String],
    status: Option<&[Status]>,
    sources: &dyn SourceTexts,
) -> String {
    // Findings come sorted by path, so the line index of one file serves a run of them.
    let mut current: Option<(&str, Option<Positions<'_>>)> = None;
    let mut out = String::new();
    for (i, finding) in findings.iter().enumerate() {
        if current.as_ref().is_none_or(|(path, _)| *path != finding.path) {
            current = Some((&finding.path, sources.positions(&finding.path)));
        }
        let index = current.as_ref().and_then(|(_, index)| index.as_ref());
        let mut w = Writer::appending(std::mem::take(&mut out));
        w.begin_object();
        if let Some(id) = ids.get(i) {
            w.field("id", id);
        }
        w.field("rule", &finding.rule)
            .field("severity", finding.severity.as_str())
            .field("path", &finding.path);
        w.field("message", &finding.message).field("identity", &finding.identity.to_hex());
        if let Some(status) = status.and_then(|s| s.get(i)) {
            w.field("status", status.as_str());
        }
        write_range(&mut w, "range", index, finding.span);
        w.key("labels").begin_array();
        for label in &finding.labels {
            w.begin_object().field("message", &label.message);
            write_range(&mut w, "range", index, label.span);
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
                    write_range(&mut w, "range", index, edit.span);
                    w.field("replacement", &edit.replacement).end_object();
                }
                w.end_array().end_object();
            }
        }
        w.end_object();
        out = w.finish();
        out.push('\n');
    }
    out
}

/// A range with one-based lines and columns in UTF-8 bytes; without an index, which happens
/// when the source cannot be read, lines and columns are 1.
fn write_range(w: &mut Writer, key: &str, index: Option<&Positions<'_>>, span: Span) {
    let at = |offset| index.map_or((0, 0), |index| index.line_column(offset));
    let (start, end) = (at(span.start), at(span.end));
    w.key(key).begin_object();
    w.field_number("start_offset", span.start.into()).field_number("end_offset", span.end.into());
    w.field_number("start_line", u64::from(start.0) + 1).field_number("start_column", u64::from(start.1) + 1);
    w.field_number("end_line", u64::from(end.0) + 1).field_number("end_column", u64::from(end.1) + 1);
    w.end_object();
}

/// SARIF 2.1.0, with columns in UTF-16 code units as SARIF expects by default.
///
/// The rules that have findings are described with what `rules` says about them. The
/// identity of each finding is given as a partial fingerprint, so code scanning services
/// can track findings across commits; its short id and notes are in its properties. Fixes
/// carry their applicability in their properties.
#[must_use]
pub fn sarif(
    findings: &[Finding],
    ids: &[String],
    sources: &dyn SourceTexts,
    tool_version: &str,
    rules: &[RuleMeta<'_>],
) -> String {
    let mut current: Option<(&str, Option<Positions<'_>>)> = None;
    let used: std::collections::BTreeSet<&str> = findings.iter().map(|f| f.rule.as_str()).collect();
    let index: BTreeMap<&str, usize> = used.iter().enumerate().map(|(i, rule)| (*rule, i)).collect();
    let mut w = Writer::new();
    w.begin_object();
    w.field("$schema", "https://json.schemastore.org/sarif-2.1.0.json").field("version", "2.1.0");
    w.key("runs").begin_array().begin_object();
    w.key("tool").begin_object().key("driver").begin_object();
    w.field("name", "tx0").field("version", tool_version);
    w.key("rules").begin_array();
    for rule in &used {
        w.begin_object().field("id", rule);
        if let Some(meta) = rules.iter().find(|m| m.id == *rule) {
            w.key("shortDescription").begin_object().field("text", meta.summary).end_object();
            w.key("defaultConfiguration").begin_object().field("level", sarif_level(meta.level)).end_object();
            w.key("properties").begin_object().field("tier", meta.tier);
            w.key("tags").begin_array();
            for tag in meta.tags {
                w.string(tag);
            }
            w.end_array().end_object();
        }
        w.end_object();
    }
    w.end_array().end_object().end_object();
    w.field("columnKind", "utf16CodeUnits");
    w.key("results").begin_array();
    for (i, finding) in findings.iter().enumerate() {
        if current.as_ref().is_none_or(|(path, _)| *path != finding.path) {
            current = Some((&finding.path, sources.positions(&finding.path)));
        }
        let cache = current.as_ref().and_then(|(_, positions)| positions.as_ref());
        w.begin_object().field("ruleId", &finding.rule);
        if let Some(&rule_index) = index.get(finding.rule.as_str()) {
            w.field_number("ruleIndex", rule_index as u64);
        }
        w.field("level", finding.severity.as_str());
        w.key("message").begin_object().field("text", &finding.message).end_object();
        w.key("locations").begin_array().begin_object();
        sarif_location(&mut w, cache, &finding.path, finding.span);
        w.end_object().end_array();
        if !finding.labels.is_empty() {
            w.key("relatedLocations").begin_array();
            for (n, label) in finding.labels.iter().enumerate() {
                w.begin_object().field_number("id", n as u64 + 1);
                sarif_location(&mut w, cache, &finding.path, label.span);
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
            w.key("artifactLocation").begin_object().field("uri", &uri(&finding.path)).end_object();
            w.key("replacements").begin_array();
            for edit in &fix.edits {
                w.begin_object();
                w.key("deletedRegion");
                sarif_region(&mut w, cache, edit.span);
                w.key("insertedContent").begin_object().field("text", &edit.replacement).end_object();
                w.end_object();
            }
            w.end_array().end_object().end_array();
            w.key("properties")
                .begin_object()
                .field("applicability", fix.applicability.as_str())
                .end_object();
            w.end_object().end_array();
        }
        w.key("properties").begin_object();
        if let Some(id) = ids.get(i) {
            w.field("id", id);
        }
        w.key("notes").begin_array();
        for note in &finding.notes {
            w.string(note);
        }
        w.end_array().end_object();
        w.end_object();
    }
    w.end_array().end_object().end_array().end_object();
    w.finish()
}

/// A relative path as the URI reference SARIF asks for: every byte other than letters,
/// digits, `-._~` and the separator `/` is percent-encoded, so that spaces, `#`, `%`, `:`
/// and non-ASCII names survive a consumer that parses the URI.
fn uri(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for &b in path.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(char::from(b"0123456789ABCDEF"[usize::from(b >> 4)]));
            out.push(char::from(b"0123456789ABCDEF"[usize::from(b & 15)]));
        }
    }
    out
}

fn sarif_level(level: &str) -> &'static str {
    match level {
        "error" => "error",
        "note" => "note",
        "off" => "none",
        _ => "warning",
    }
}

fn sarif_location(w: &mut Writer, positions: Option<&Positions<'_>>, path: &str, span: Span) {
    w.key("physicalLocation").begin_object();
    w.key("artifactLocation").begin_object().field("uri", &uri(path)).end_object();
    w.key("region");
    sarif_region(w, positions, span);
    w.end_object();
}

fn sarif_region(w: &mut Writer, positions: Option<&Positions<'_>>, span: Span) {
    let at = |offset| {
        positions.map_or(Position { line: 0, column_utf8: 0, column_utf16: 0 }, |p| p.position(offset))
    };
    let (start, end) = (at(span.start), at(span.end));
    w.begin_object();
    w.field_number("startLine", u64::from(start.line) + 1)
        .field_number("startColumn", u64::from(start.column_utf16) + 1);
    w.field_number("endLine", u64::from(end.line) + 1)
        .field_number("endColumn", u64::from(end.column_utf16) + 1);
    w.field_number("byteOffset", span.start.into()).field_number("byteLength", span.len().into());
    w.end_object();
}
