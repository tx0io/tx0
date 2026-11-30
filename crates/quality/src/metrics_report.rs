//! The report of `tx0 metrics`: totals, the functions that stand out, and every file and
//! function in JSON.

use std::fmt::Write as _;

use tx0_json::Value;
use tx0_metrics::Function;

use crate::duplication::{Duplicate, Duplication};
use crate::{Measured, MeasuredFile, hundredths};
use tx0_json::build::{array, count, num, obj, percent, text};

/// What functions are ranked by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Complexity,
    Nesting,
    Length,
    Params,
}

impl Sort {
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "complexity" => Some(Self::Complexity),
            "nesting" => Some(Self::Nesting),
            "length" => Some(Self::Length),
            "params" => Some(Self::Params),
            _ => None,
        }
    }

    fn key(self, f: &Function) -> u32 {
        match self {
            Self::Complexity => f.complexity,
            Self::Nesting => f.nesting,
            Self::Length => f.length,
            Self::Params => f.params,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// How many functions are listed, highest first; 0 lists none.
    pub top: usize,
    pub sort: Sort,
}

impl Default for Options {
    fn default() -> Self {
        Self { top: 10, sort: Sort::Complexity }
    }
}

/// The `top` functions by `sort`, then by the other measures, path and line.
#[must_use]
pub fn top_functions(measured: &Measured, options: Options) -> Vec<(&MeasuredFile, &Function)> {
    let mut all: Vec<(&MeasuredFile, &Function)> = measured
        .files
        .iter()
        .flat_map(|file| file.metrics.functions.iter().map(move |f| (file, f)))
        .collect();
    all.sort_by(|(fa, a), (fb, b)| {
        let rank = |f: &Function| (options.sort.key(f), f.complexity, f.nesting, f.length);
        rank(b).cmp(&rank(a)).then_with(|| (fa.path.as_str(), a.line).cmp(&(fb.path.as_str(), b.line)))
    });
    all.truncate(options.top);
    all
}

/// The report for people.
#[must_use]
pub fn human(measured: &Measured, duplication: Option<&Duplication>, options: Options) -> String {
    let totals = measured.totals();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{} files, {} lines, {} lines of code, {} comment lines ({} of code)",
        totals.files,
        totals.lines,
        totals.code,
        totals.comments,
        crate::percent(hundredths(totals.comments, totals.code))
    );
    let average = (totals.complexity * 10).checked_div(totals.functions).unwrap_or(0);
    let _ = writeln!(
        out,
        "{} functions; complexity {} in total, {}.{} per function, at most {}; nesting at most {}",
        totals.functions,
        totals.complexity,
        average / 10,
        average % 10,
        totals.max_complexity,
        totals.max_nesting
    );
    let _ = writeln!(
        out,
        "longest function {} lines of code; most parameters {}",
        totals.max_length, totals.max_params
    );
    let top = top_functions(measured, options);
    let files = |one: bool| if one { "file" } else { "files" };
    let mut after =
        format!("{} {} measured, {} from the cache", totals.files, files(totals.files == 1), measured.cached);
    if measured.generated > 0 {
        let _ =
            write!(after, ", {} generated {} left out", measured.generated, files(measured.generated == 1));
    }
    after.push('\n');
    for path in &measured.unreadable {
        let _ = writeln!(after, "note: {path} is not valid UTF-8 and was not measured");
    }
    if !top.is_empty() {
        let name = match options.sort {
            Sort::Complexity => "complexity",
            Sort::Nesting => "nesting",
            Sort::Length => "length",
            Sort::Params => "parameters",
        };
        let _ = writeln!(out, "\nfunctions by {name}:");
        let _ = writeln!(out, "  complexity  nesting  length  params  function");
        for (file, f) in top {
            let _ = writeln!(
                out,
                "  {:>10}  {:>7}  {:>6}  {:>6}  {}:{} {}",
                f.complexity, f.nesting, f.length, f.params, file.path, f.line, f.name
            );
        }
    }
    if let Some(d) = duplication {
        out.push_str(&duplication_text(d, options.top));
    }
    out.push('\n');
    out.push_str(&after);
    out
}

/// The duplication section of the report for people.
#[must_use]
pub fn duplication_text(d: &Duplication, top: usize) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "\nduplicated: {} of {} lines of code ({}) in {} runs of at least {} tokens",
        d.duplicated,
        d.code,
        crate::percent(d.density()),
        d.duplicates.len(),
        d.options.min_tokens
    );
    let mut longest: Vec<&Duplicate> = d.duplicates.iter().collect();
    longest.sort_by(|a, b| b.tokens.cmp(&a.tokens).then_with(|| a.cmp(b)));
    for dup in longest.into_iter().take(top) {
        let _ = writeln!(
            out,
            "  {:>5} tokens  {}:{}-{}  repeats  {}:{}-{}",
            dup.tokens,
            dup.copy.path,
            dup.copy.first_line,
            dup.copy.last_line,
            dup.original.path,
            dup.original.first_line,
            dup.original.last_line
        );
    }
    out
}

/// Duplication as JSON: the totals, every duplicated run and the duplicated lines of each
/// file.
#[must_use]
pub fn duplication_value(d: &Duplication) -> Value {
    let location = |l: &crate::duplication::Location| {
        obj(vec![("path", text(&l.path)), ("first_line", num(l.first_line)), ("last_line", num(l.last_line))])
    };
    obj(vec![
        ("code", num(d.code)),
        ("duplicated", num(d.duplicated)),
        ("density", percent(d.density())),
        ("min_tokens", num(d.options.min_tokens)),
        ("min_lines", num(d.options.min_lines)),
        (
            "duplicates",
            array(d.duplicates.iter().map(|dup| {
                obj(vec![
                    ("copy", location(&dup.copy)),
                    ("original", location(&dup.original)),
                    ("tokens", num(dup.tokens)),
                ])
            })),
        ),
        (
            "files",
            array(
                d.files
                    .iter()
                    .map(|f| obj(vec![("path", text(&f.path)), ("duplicated", count(f.lines.len()))])),
            ),
        ),
    ])
}

/// Every file with its totals, one per line.
#[must_use]
pub fn files_table(measured: &Measured) -> String {
    let mut out = String::from("   lines    code  comments  functions  complexity  file\n");
    for file in &measured.files {
        let m = &file.metrics;
        let _ = writeln!(
            out,
            "{:>8}  {:>6}  {:>8}  {:>9}  {:>10}  {}",
            m.lines,
            m.code,
            m.comments,
            m.functions.len(),
            m.complexity,
            file.path
        );
    }
    out
}

/// One file with its functions.
#[must_use]
pub fn file_value(file: &MeasuredFile) -> Value {
    let m = &file.metrics;
    obj(vec![
        ("path", text(&file.path)),
        ("language", text(file.language)),
        ("lines", num(m.lines)),
        ("code", num(m.code)),
        ("comments", num(m.comments)),
        ("complexity", num(m.complexity)),
        ("nesting", num(m.nesting)),
        ("functions", array(m.functions.iter().map(function_value))),
    ])
}

#[must_use]
pub fn function_value(f: &Function) -> Value {
    obj(vec![
        ("name", text(&f.name)),
        ("line", num(f.line)),
        ("end_line", num(f.end_line)),
        ("length", num(f.length)),
        ("params", num(f.params)),
        ("complexity", num(f.complexity)),
        ("nesting", num(f.nesting)),
    ])
}

/// The totals.
#[must_use]
pub fn totals_value(measured: &Measured) -> Value {
    let t = measured.totals();
    obj(vec![
        ("files", num(t.files)),
        ("lines", num(t.lines)),
        ("code", num(t.code)),
        ("comments", num(t.comments)),
        ("comment_density", percent(hundredths(t.comments, t.code))),
        ("functions", num(t.functions)),
        ("complexity", num(t.complexity)),
        ("nesting", num(t.nesting)),
        ("max_complexity", num(t.max_complexity)),
        ("max_nesting", num(t.max_nesting)),
        ("max_length", num(t.max_length)),
        ("max_params", num(t.max_params)),
    ])
}

/// The ranked functions, each with its path.
#[must_use]
pub fn top_value(measured: &Measured, options: Options) -> Value {
    array(top_functions(measured, options).into_iter().map(|(file, f)| {
        let Value::Object(mut members) = function_value(f) else { unreachable!("an object") };
        members.insert(0, ("path".to_owned(), text(&file.path)));
        Value::Object(members)
    }))
}

/// The whole report: totals, the ranked functions, duplication and, with `files`, every
/// file.
#[must_use]
pub fn value(measured: &Measured, duplication: Option<&Duplication>, options: Options, files: bool) -> Value {
    let mut members = vec![("totals", totals_value(measured)), ("top", top_value(measured, options))];
    if let Some(d) = duplication {
        members.push(("duplication", duplication_value(d)));
    }
    if files {
        members.push(("files", array(measured.files.iter().map(file_value))));
    }
    members.push(("cached", count(measured.cached)));
    members.push(("generated", count(measured.generated)));
    members.push(("unreadable", array(measured.unreadable.iter().map(|p| text(p)))));
    obj(members)
}

/// What the units of the shares in [`compact_value`] are.
pub const UNITS: [(&str, &str); 4] = [
    ("comment_density", "comment lines per 100 lines of code (a percent of lines of code)"),
    (
        "nesting",
        "a score, not a depth: each decision point counts one plus the decisions and nested functions around it, summed over the function",
    ),
    ("duplication.density", "duplicated lines of code per 100 lines of code (a percent)"),
    ("length", "lines of code of a function"),
];

/// The report for the `metrics` tool, which must stay small whatever the scope: the totals,
/// the `top` functions (the only list of functions), the `top` longest duplicated runs and,
/// with `files`, at most `max_files` files with their totals and the count of their
/// functions. Each list says how many it left out.
#[must_use]
pub fn compact_value(
    measured: &Measured,
    duplication: Option<&Duplication>,
    options: Options,
    files: bool,
    max_files: usize,
) -> Value {
    let all_functions: usize = measured.files.iter().map(|f| f.metrics.functions.len()).sum();
    let top = top_value(measured, options);
    let shown = match &top {
        Value::Array(items) => items.len(),
        _ => 0,
    };
    let mut members = vec![
        ("totals", totals_value(measured)),
        ("units", obj(UNITS.iter().map(|(name, unit)| (*name, text(unit))).collect())),
        ("top", top),
        ("functions_not_listed", count(all_functions - shown)),
    ];
    if let Some(d) = duplication {
        let mut longest: Vec<&Duplicate> = d.duplicates.iter().collect();
        longest.sort_by(|a, b| b.tokens.cmp(&a.tokens).then_with(|| a.cmp(b)));
        longest.truncate(options.top);
        let location = |l: &crate::duplication::Location| {
            obj(vec![
                ("path", text(&l.path)),
                ("first_line", num(l.first_line)),
                ("last_line", num(l.last_line)),
            ])
        };
        members.push((
            "duplication",
            obj(vec![
                ("code", num(d.code)),
                ("duplicated", num(d.duplicated)),
                ("density", percent(d.density())),
                ("min_tokens", num(d.options.min_tokens)),
                ("runs", count(d.duplicates.len())),
                (
                    "longest",
                    array(longest.iter().map(|dup| {
                        obj(vec![
                            ("copy", location(&dup.copy)),
                            ("original", location(&dup.original)),
                            ("tokens", num(dup.tokens)),
                        ])
                    })),
                ),
                ("runs_not_listed", count(d.duplicates.len() - longest.len())),
            ]),
        ));
    }
    if files {
        let listed = measured.files.iter().take(max_files).map(|file| {
            let m = &file.metrics;
            obj(vec![
                ("path", text(&file.path)),
                ("language", text(file.language)),
                ("lines", num(m.lines)),
                ("code", num(m.code)),
                ("comments", num(m.comments)),
                ("complexity", num(m.complexity)),
                ("nesting", num(m.nesting)),
                ("functions", count(m.functions.len())),
            ])
        });
        members.push(("files", array(listed)));
        members.push(("files_not_listed", count(measured.files.len().saturating_sub(max_files))));
    }
    members.push(("cached", count(measured.cached)));
    members.push(("generated", count(measured.generated)));
    members.push(("unreadable", array(measured.unreadable.iter().map(|p| text(p)))));
    obj(members)
}
