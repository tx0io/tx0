//! Output formats. Every format writes findings in the order of [`sort_findings`], so the
//! same findings always give the same bytes.
//!
//! Each format is written to any [`fmt::Write`], piece by piece, so a caller can stream a
//! report of any size into one buffered writer; the functions that return a `String` are
//! the same writers into a string. Findings are taken by reference, and formatting a
//! finding allocates nothing in the human and JSON formats.
//!
//! [`sort_findings`]: crate::sort_findings

use std::collections::BTreeMap;
use std::fmt;

use crate::agent::Status;
use crate::{Finding, LineIndex, Position, Span};
use tx0_json::Writer;

/// Source texts by path, for excerpts and line numbers.
pub type Sources<'a> = BTreeMap<&'a str, &'a str>;

pub(crate) const TAB_WIDTH: usize = 4;

pub(crate) struct Located<'a> {
    pub(crate) text: &'a str,
    pub(crate) index: LineIndex,
}

pub(crate) fn locate<'a>(
    sources: &Sources<'a>,
    cache: &mut BTreeMap<&'a str, Located<'a>>,
    path: &str,
) -> Option<()> {
    let (&key, &text) = sources.get_key_value(path)?;
    cache.entry(key).or_insert_with(|| Located { text, index: LineIndex::new(text) });
    Some(())
}

pub(crate) fn position(cache: &BTreeMap<&str, Located<'_>>, path: &str, offset: u32) -> Position {
    cache
        .get(path)
        .map_or(Position { line: 0, column_utf8: 0, column_utf16: 0 }, |l| l.index.position(l.text, offset))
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

fn refs<'a>(findings: &'a [Finding], ids: &'a [String]) -> (Vec<&'a Finding>, Vec<&'a str>) {
    (findings.iter().collect(), ids.iter().map(String::as_str).collect())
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
pub fn human(findings: &[Finding], ids: &[String], sources: &Sources<'_>) -> String {
    let (findings, ids) = refs(findings, ids);
    let mut out = String::new();
    let _ = write_human(&mut out, &findings, &ids, sources);
    out
}

/// [`human`], written to `out`.
///
/// # Errors
///
/// Errors of `out`.
pub fn write_human(
    out: &mut dyn fmt::Write,
    findings: &[&Finding],
    ids: &[&str],
    sources: &Sources<'_>,
) -> fmt::Result {
    let mut cache = BTreeMap::new();
    for (i, finding) in findings.iter().enumerate() {
        locate(sources, &mut cache, &finding.path);
        let located = cache.get(finding.path.as_str());
        let start = position(&cache, &finding.path, finding.span.start);
        writeln!(out, "{}[{}]: {}", finding.severity, finding.rule, finding.message)?;
        let lines = || {
            std::iter::once((finding.span, ""))
                .chain(finding.labels.iter().map(|l| (l.span, l.message.as_str())))
        };
        // The gutter is as wide as the largest line number shown.
        let gutter = located.map_or(1, |l| {
            lines().filter_map(|(span, _)| excerpt_line(l, span)).max().map_or(1, |n| digits(n + 1))
        });
        let shown = located.is_some_and(|l| lines().any(|(span, _)| excerpt_line(l, span).is_some()));
        spaces(out, gutter)?;
        write!(out, "--> {}:{}:{}", finding.path, start.line + 1, start.column_utf8 + 1)?;
        match ids.get(i) {
            Some(id) => writeln!(out, "  {id}")?,
            None => out.write_char('\n')?,
        }
        if let (Some(located), true) = (located, shown) {
            spaces(out, gutter)?;
            out.write_str(" |\n")?;
            for (span, message) in lines() {
                excerpt(out, located, span, message, gutter)?;
            }
        }
        if !finding.notes.is_empty() || finding.fix.is_some() {
            spaces(out, gutter)?;
            out.write_str(" |\n")?;
        }
        for note in &finding.notes {
            spaces(out, gutter)?;
            writeln!(out, " = note: {note}")?;
        }
        if let Some(fix) = &finding.fix {
            spaces(out, gutter)?;
            writeln!(out, " = fix ({}): {}", fix.applicability.as_str(), fix.description)?;
        }
        out.write_char('\n')?;
    }
    Ok(())
}

fn digits(mut n: u32) -> usize {
    let mut count = 1;
    while n >= 10 {
        n /= 10;
        count += 1;
    }
    count
}

fn spaces(out: &mut dyn fmt::Write, n: usize) -> fmt::Result {
    repeat(out, ' ', n)
}

fn repeat(out: &mut dyn fmt::Write, c: char, n: usize) -> fmt::Result {
    for _ in 0..n {
        out.write_char(c)?;
    }
    Ok(())
}

/// What an excerpt of a span shows: the zero-based line number, the line, the width of
/// the text before the span and the width of the span on its first line, tabs counted as
/// [`TAB_WIDTH`]. `None` when the span cannot be shown.
pub(crate) fn excerpt_parts<'a>(located: &Located<'a>, span: Span) -> Option<(u32, &'a str, usize, usize)> {
    let start = located.index.position(located.text, span.start);
    let (line_start, line_end) = located.index.line_range(start.line)?;
    let line = located.text.get(line_start as usize..line_end as usize)?;
    let line = line.strip_suffix('\r').unwrap_or(line);
    let from = (span.start - line_start) as usize;
    let to = (span.end.min(line_start + u32::try_from(line.len()).ok()?) - line_start) as usize;
    let width = |s: &str| s.chars().map(|c| if c == '\t' { TAB_WIDTH } else { 1 }).sum::<usize>();
    let indent = width(line.get(..from)?);
    let carets = width(line.get(from..to.max(from))?).max(1);
    Some((start.line, line, indent, carets))
}

fn excerpt_line(located: &Located<'_>, span: Span) -> Option<u32> {
    excerpt_parts(located, span).map(|(line, ..)| line)
}

/// One excerpt: the line with tabs expanded, and the marker line below it. A span over
/// several lines is underlined to the end of its first line.
fn excerpt(
    out: &mut dyn fmt::Write,
    located: &Located<'_>,
    span: Span,
    message: &str,
    gutter: usize,
) -> fmt::Result {
    let Some((number, line, indent, carets)) = excerpt_parts(located, span) else { return Ok(()) };
    write!(out, "{:>gutter$} | ", number + 1)?;
    for part in line.split_inclusive('\t') {
        match part.strip_suffix('\t') {
            Some(part) => {
                out.write_str(part)?;
                spaces(out, TAB_WIDTH)?;
            }
            None => out.write_str(part)?,
        }
    }
    out.write_char('\n')?;
    spaces(out, gutter)?;
    out.write_str(" | ")?;
    spaces(out, indent)?;
    repeat(out, '^', carets)?;
    if !message.is_empty() {
        out.write_char(' ')?;
        out.write_str(message)?;
    }
    out.write_char('\n')
}

/// One JSON object per line and finding, with its id, byte offsets and one-based lines and
/// columns (columns in UTF-8 bytes). With `status`, each object says whether the finding is
/// new since the previous run.
#[must_use]
pub fn json_lines(
    findings: &[Finding],
    ids: &[String],
    status: Option<&[Status]>,
    sources: &Sources<'_>,
) -> String {
    let (findings, ids) = refs(findings, ids);
    let mut out = String::new();
    let _ = write_json_lines(&mut out, &findings, &ids, status, sources);
    out
}

/// The 64 hexadecimal digits of an identity, without allocating.
fn hex<'b>(identity: &tx0_fingerprint::Fingerprint, buffer: &'b mut [u8; 64]) -> &'b str {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    for (i, byte) in identity.as_bytes().iter().enumerate() {
        buffer[2 * i] = DIGITS[usize::from(byte >> 4)];
        buffer[2 * i + 1] = DIGITS[usize::from(byte & 0x0f)];
    }
    std::str::from_utf8(buffer).unwrap_or_default()
}

/// [`json_lines`], written to `out`.
///
/// # Errors
///
/// Errors of `out`.
pub fn write_json_lines(
    out: &mut dyn fmt::Write,
    findings: &[&Finding],
    ids: &[&str],
    status: Option<&[Status]>,
    sources: &Sources<'_>,
) -> fmt::Result {
    let mut cache = BTreeMap::new();
    let mut w = Writer::new();
    let mut digits = [0; 64];
    for (i, finding) in findings.iter().enumerate() {
        locate(sources, &mut cache, &finding.path);
        w.begin_object();
        if let Some(id) = ids.get(i) {
            w.field("id", id);
        }
        w.field("rule", &finding.rule)
            .field("severity", finding.severity.as_str())
            .field("path", &finding.path);
        w.field("message", &finding.message).field("identity", hex(&finding.identity, &mut digits));
        if let Some(status) = status.and_then(|s| s.get(i)) {
            w.field("status", status.as_str());
        }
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
        w.drain_to(out)?;
        out.write_char('\n')?;
    }
    Ok(())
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
    sources: &Sources<'_>,
    tool_version: &str,
    rules: &[RuleMeta<'_>],
) -> String {
    let (findings, ids) = refs(findings, ids);
    let mut out = String::new();
    let _ = write_sarif(&mut out, &findings, &ids, sources, tool_version, rules);
    out
}

/// [`sarif`], written to `out`, without a newline at the end.
///
/// # Errors
///
/// Errors of `out`.
pub fn write_sarif(
    out: &mut dyn fmt::Write,
    findings: &[&Finding],
    ids: &[&str],
    sources: &Sources<'_>,
    tool_version: &str,
    rules: &[RuleMeta<'_>],
) -> fmt::Result {
    let mut cache = BTreeMap::new();
    let used: std::collections::BTreeSet<&str> = findings.iter().map(|f| f.rule.as_str()).collect();
    let index: BTreeMap<&str, usize> = used.iter().enumerate().map(|(i, rule)| (*rule, i)).collect();
    let meta: BTreeMap<&str, &RuleMeta<'_>> = rules.iter().rev().map(|m| (m.id, m)).collect();
    let mut w = Writer::new();
    w.begin_object();
    w.field("$schema", "https://json.schemastore.org/sarif-2.1.0.json").field("version", "2.1.0");
    w.key("runs").begin_array().begin_object();
    w.key("tool").begin_object().key("driver").begin_object();
    w.field("name", "tx0").field("version", tool_version);
    w.key("rules").begin_array();
    for rule in &used {
        w.begin_object().field("id", rule);
        if let Some(meta) = meta.get(rule) {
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
    // Findings are sorted by path, so the URI of a path is made once.
    let mut uri_of: (&str, String) = ("", String::new());
    for (i, finding) in findings.iter().enumerate() {
        locate(sources, &mut cache, &finding.path);
        if uri_of.0 != finding.path || i == 0 {
            uri_of = (&finding.path, uri(&finding.path));
        }
        let uri = uri_of.1.as_str();
        w.begin_object().field("ruleId", &finding.rule);
        if let Some(&rule_index) = index.get(finding.rule.as_str()) {
            w.field_number("ruleIndex", rule_index as u64);
        }
        w.field("level", finding.severity.as_str());
        w.key("message").begin_object().field("text", &finding.message).end_object();
        w.key("locations").begin_array().begin_object();
        sarif_location(&mut w, &cache, &finding.path, uri, finding.span);
        w.end_object().end_array();
        if !finding.labels.is_empty() {
            w.key("relatedLocations").begin_array();
            for (n, label) in finding.labels.iter().enumerate() {
                w.begin_object().field_number("id", n as u64 + 1);
                sarif_location(&mut w, &cache, &finding.path, uri, label.span);
                w.key("message").begin_object().field("text", &label.message).end_object();
                w.end_object();
            }
            w.end_array();
        }
        let mut digits = [0; 64];
        w.key("partialFingerprints")
            .begin_object()
            .field("tx0/v1", hex(&finding.identity, &mut digits))
            .end_object();
        if let Some(fix) = &finding.fix {
            w.key("fixes").begin_array().begin_object();
            w.key("description").begin_object().field("text", &fix.description).end_object();
            w.key("artifactChanges").begin_array().begin_object();
            w.key("artifactLocation").begin_object().field("uri", uri).end_object();
            w.key("replacements").begin_array();
            for edit in &fix.edits {
                w.begin_object();
                w.key("deletedRegion");
                sarif_region(&mut w, &cache, &finding.path, edit.span);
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
        w.drain_to(out)?;
    }
    w.end_array().end_object().end_array().end_object();
    w.drain_to(out)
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

fn sarif_location(w: &mut Writer, cache: &BTreeMap<&str, Located<'_>>, path: &str, uri: &str, span: Span) {
    w.key("physicalLocation").begin_object();
    w.key("artifactLocation").begin_object().field("uri", uri).end_object();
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
