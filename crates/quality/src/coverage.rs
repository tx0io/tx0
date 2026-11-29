//! Coverage reports of a tree: reading them, mapping them to its files, and the report of
//! `tx0 coverage`, overall and on new code.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use tx0_coverage::{Count, Format, Mapped};
use tx0_json::Value;

use crate::{NewLines, contains, hundredths, percent};
use tx0_json::build::{array, num, obj, percent as percent_value, text};

/// The reports of a tree, merged and mapped to its files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Loaded {
    pub mapped: Mapped,
    /// Each report with its format.
    pub reports: Vec<(String, Format)>,
}

/// Bytes of one coverage report read at most; a larger one is refused with an error rather
/// than read whole into memory.
pub const MAX_REPORT_BYTES: u64 = 1 << 30;

/// Reads the reports at `paths` (relative to `root` or absolute) and maps them to `tree`,
/// the paths of the files of the tree.
///
/// # Errors
///
/// If a report cannot be read, is larger than [`MAX_REPORT_BYTES`] or is in none of the
/// formats.
pub fn load(root: &Path, paths: &[String], tree: &[&str]) -> Result<Loaded, String> {
    let mut merged = tx0_coverage::Coverage::default();
    let mut reports = Vec::new();
    for path in paths {
        let full = root.join(path);
        let text = read_report(&full, MAX_REPORT_BYTES)?;
        let (format, coverage) = tx0_coverage::parse(&text).map_err(|e| format!("{path}: {e}"))?;
        merged.merge(coverage);
        reports.push((path.clone(), format));
    }
    let root = root.to_string_lossy().replace('\\', "/");
    Ok(Loaded { mapped: merged.map(tree, &root), reports })
}

/// The text of a report, if it is no larger than `limit` bytes.
fn read_report(full: &Path, limit: u64) -> Result<String, String> {
    use std::io::Read as _;
    let cannot = |e: std::io::Error| format!("cannot read {}: {e}", full.display());
    let file = fs::File::open(full).map_err(cannot)?;
    let mut text = String::new();
    file.take(limit + 1).read_to_string(&mut text).map_err(cannot)?;
    if text.len() as u64 > limit {
        return Err(format!(
            "{} is larger than {} MiB, the most tx0 reads of a coverage report",
            full.display(),
            limit >> 20
        ));
    }
    Ok(text)
}

/// Coverage of the new lines, overall and by file, with the new lines that were not run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnNewCode {
    pub total: Count,
    /// Files with coverable new lines: path, count, lines not run.
    pub files: Vec<(String, Count, Vec<u32>)>,
}

#[must_use]
pub fn on_new_code(mapped: &Mapped, new: &NewLines) -> OnNewCode {
    let mut out = OnNewCode::default();
    for (path, ranges) in new {
        let Some(lines) = mapped.files.get(path) else { continue };
        let count = Count::of(lines, |l| contains(ranges, l));
        if count.coverable == 0 {
            continue;
        }
        let missed =
            lines.iter().filter(|(l, h)| **h == 0 && contains(ranges, **l)).map(|(l, _)| *l).collect();
        out.total.add(count);
        out.files.push((path.clone(), count, missed));
    }
    out
}

/// Line numbers as ranges, such as `3-5, 9`.
#[must_use]
pub fn ranges_text(lines: &[u32]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < lines.len() {
        let mut j = i;
        while j + 1 < lines.len() && lines[j + 1] == lines[j] + 1 {
            j += 1;
        }
        if !out.is_empty() {
            out.push_str(", ");
        }
        if i == j {
            let _ = write!(out, "{}", lines[i]);
        } else {
            let _ = write!(out, "{}-{}", lines[i], lines[j]);
        }
        i = j + 1;
    }
    out
}

fn share(c: Count) -> String {
    format!("{} ({} of {} lines)", percent(hundredths(c.covered, c.coverable)), c.covered, c.coverable)
}

/// The files with the most lines not run, at most `top`.
fn least_covered(mapped: &Mapped, top: usize) -> Vec<(&str, Count)> {
    let mut files: Vec<(&str, Count)> =
        mapped.files.iter().map(|(p, lines)| (p.as_str(), Count::of(lines, |_| true))).collect();
    files.retain(|(_, c)| c.covered < c.coverable);
    files
        .sort_by(|a, b| (b.1.coverable - b.1.covered).cmp(&(a.1.coverable - a.1.covered)).then(a.0.cmp(b.0)));
    files.truncate(top);
    files
}

/// The report for people.
#[must_use]
pub fn human(loaded: &Loaded, new: Option<(&str, &OnNewCode)>, top: usize) -> String {
    let mut out = String::new();
    let total = loaded.mapped.total();
    let files = loaded.mapped.files.len();
    let noun = if files == 1 { "file" } else { "files" };
    let _ = writeln!(out, "line coverage: {} in {files} {noun}", share(total));
    if let Some((since, on_new)) = new {
        if on_new.total.coverable == 0 {
            let _ = writeln!(out, "new code since {since}: no coverable lines");
        } else {
            let _ = writeln!(out, "new code since {since}: {}", share(on_new.total));
            for (path, count, missed) in &on_new.files {
                if !missed.is_empty() {
                    let _ = writeln!(
                        out,
                        "  {path}: {} covered; not run: {}",
                        share(*count),
                        ranges_text(missed)
                    );
                }
            }
        }
    }
    let least = least_covered(&loaded.mapped, top);
    if !least.is_empty() {
        out.push_str("\nfiles with the most lines not run:\n");
        for (path, c) in least {
            let _ = writeln!(
                out,
                "  {:>6} not run  {:>7}  {path}",
                c.coverable - c.covered,
                percent(hundredths(c.covered, c.coverable))
            );
        }
    }
    let reports: Vec<String> = loaded.reports.iter().map(|(p, f)| format!("{p} ({})", f.as_str())).collect();
    let _ = writeln!(out, "\nreports: {}", reports.join(", "));
    if !loaded.mapped.unmapped.is_empty() {
        let shown: Vec<&str> = loaded.mapped.unmapped.iter().take(5).map(String::as_str).collect();
        let more = loaded.mapped.unmapped.len().saturating_sub(shown.len());
        let more = if more > 0 { format!(" and {more} more") } else { String::new() };
        let _ = writeln!(out, "note: no file of the tree for {}{more}", shown.join(", "));
    }
    out
}

fn count_value(c: Count) -> Value {
    obj(vec![
        ("coverable", num(c.coverable)),
        ("covered", num(c.covered)),
        ("coverage", percent_value(hundredths(c.covered, c.coverable))),
    ])
}

/// The report as JSON: totals, every file, new code and unmapped paths.
#[must_use]
pub fn value(loaded: &Loaded, new: Option<(&str, &OnNewCode)>) -> Value {
    let files = loaded.mapped.files.iter().map(|(path, lines)| {
        let Value::Object(mut members) = count_value(Count::of(lines, |_| true)) else {
            unreachable!("an object")
        };
        members.insert(0, ("path".to_owned(), text(path)));
        Value::Object(members)
    });
    let mut members = vec![("total", count_value(loaded.mapped.total())), ("files", array(files))];
    if let Some((since, on_new)) = new {
        let files = on_new.files.iter().map(|(path, count, missed)| {
            let Value::Object(mut members) = count_value(*count) else { unreachable!("an object") };
            members.insert(0, ("path".to_owned(), text(path)));
            members.push(("not_run".to_owned(), array(missed.iter().map(|l| num(*l)))));
            Value::Object(members)
        });
        let Value::Object(mut new_code) = count_value(on_new.total) else { unreachable!("an object") };
        new_code.insert(0, ("since".to_owned(), text(since)));
        new_code.push(("files".to_owned(), array(files)));
        members.push(("new_code", Value::Object(new_code)));
    }
    members.push((
        "reports",
        array(loaded.reports.iter().map(|(p, f)| obj(vec![("path", text(p)), ("format", text(f.as_str()))]))),
    ));
    members.push(("unmapped", array(loaded.mapped.unmapped.iter().map(|p| text(p)))));
    obj(members)
}

#[cfg(test)]
mod tests {
    use super::read_report;

    #[test]
    fn a_report_past_the_limit_is_refused_without_reading_it_whole() {
        let dir = tx0_testkit::TempDir::new();
        let path = dir.path().join("lcov.info");
        std::fs::write(&path, "x".repeat((2 << 20) + 1)).unwrap();
        let error = read_report(&path, 2 << 20).unwrap_err();
        assert!(error.ends_with("is larger than 2 MiB, the most tx0 reads of a coverage report"), "{error}");
        std::fs::write(&path, "x".repeat(2 << 20)).unwrap();
        assert_eq!(read_report(&path, 2 << 20).unwrap().len(), 2 << 20);
    }
}
