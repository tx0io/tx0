//! `tx0 suppress`: writes the suppression comment for a finding, so nobody has to remember
//! its syntax.
//!
//! The comment is placed where it suppresses the finding and nothing else. Three places are
//! tried in order: added to a suppression on the line above that gives the same reason, on
//! a new line above with the line's indentation, and at the end of the line. Each is checked
//! by checking the edited text: the finding must be gone, all other findings unchanged, and
//! no new syntax errors or problems with suppressions may appear. The first that passes is
//! written.

use std::fs;
use std::io::Write;

use tx0_diagnostics::LineIndex;
use tx0_diagnostics::suppress::Date;
use tx0_fingerprint::Fingerprint;
use tx0_rule::CommentSyntax;

use crate::check::{Tree, checker};
use crate::{Context, Error, Target, atomic};

/// What was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Suppressed {
    pub(crate) id: String,
    pub(crate) path: String,
    /// The one-based line of the comment.
    pub(crate) line: u32,
    pub(crate) comment: String,
}

pub(crate) fn run(
    target: &Target,
    id: &str,
    reason: &str,
    until: Option<&str>,
    context: &Context,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let checker = checker();
    let tree = Tree::open(&target.root, &checker, context, &crate::check::Choice::default())?
        .with_recorded_rules(&[id]);
    let done = suppress(&tree, id, reason, until)?;
    writeln!(out, "suppressed {} at {}:{}: {}", done.id, done.path, done.line, done.comment)
        .map_err(Error::output)
}

/// How a file with the content `text` writes comments: Go template comments in a Helm
/// template, the syntax of its language pack, or for a file no pack parses, the syntax tx0
/// knows for its name, and none for the rest, into which nothing is written.
pub(crate) fn syntax(tree: &Tree<'_>, path: &str, text: &str) -> CommentSyntax {
    let pack = tree.checker.reader(path);
    let templates = pack.is_none_or(|p| p.language.name == "text" || !p.comments.templates.is_empty());
    if templates && let Some(template) = tx0_rule::comments::go_template(path, text) {
        return template;
    }
    // A header may be included from C, whatever pack reads it.
    let header = path.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("h"));
    match pack {
        Some(pack) if header && pack.comments.line.contains(&"//") => tx0_rule::comments::C,
        Some(pack) if pack.language.name != "text" => pack.comments,
        _ => tx0_rule::comments::of_text_file(path),
    }
}

pub(crate) fn suppress(
    tree: &Tree<'_>,
    id: &str,
    reason: &str,
    until: Option<&str>,
) -> Result<Suppressed, Error> {
    suppress_in(tree, &[], id, reason, until)
}

/// As [`suppress`], with the finding looked up among the findings of `scope` only, which
/// spares checking the whole tree when the caller knows the finding's file.
#[allow(clippy::too_many_lines)]
pub(crate) fn suppress_in(
    tree: &Tree<'_>,
    scope: &[String],
    id: &str,
    reason: &str,
    until: Option<&str>,
) -> Result<Suppressed, Error> {
    let reason = reason.trim();
    if reason.is_empty() || reason.contains(['"', '\n', '\r']) {
        return Err(Error::Invalid("a reason is needed, on one line and without double quotes".into()));
    }
    if let Some(until) = until {
        let Some(date) = Date::parse(until) else {
            return Err(Error::Invalid(format!("`{until}` is not a date written as YYYY-MM-DD")));
        };
        if date < tree.context.today {
            return Err(Error::Invalid(format!(
                "`{until}` is in the past: a suppression until then has expired already; give a later date"
            )));
        }
    }
    let checked = tree.check_ids(&[id], scope)?;
    let index = checked.find(id)?;
    let (finding, id) = (&checked.all[index], checked.ids[index].clone());
    if finding.rule == tx0_rule::SUPPRESSION_RULE {
        return Err(Error::Invalid(format!(
            "{id} is a problem with a suppression comment; edit or remove that comment instead"
        )));
    }
    let file = tree.root.join(&finding.path);
    // The text the finding was made from: one changed since would misplace the comment.
    let Some(text) = checked.unchanged_text(&finding.path) else {
        return Err(Error::Invalid(format!(
            "{} changed after it was checked; nothing was written, suppress {id} again",
            finding.path
        )));
    };

    let until = until.map_or(String::new(), |d| format!(" until={d}"));
    let rest = format!(" reason=\"{reason}\"{until}");

    let syntax = syntax(tree, &finding.path, &text);
    // Comments of a template language are not the file's own: its parser may see syntax
    // errors in them, which change nothing.
    let template =
        tree.checker.reader(&finding.path).is_some_and(|p| p.language.name != "text" && syntax != p.comments);
    let lines = LineIndex::new(&text);
    let line = lines.position(&text, finding.span.start).line;
    let line_of = |f: &tx0_diagnostics::Finding| lines.position(&text, f.span.start).line;

    // With the second phase: a finding that follows values must be there before and gone
    // after, like any other.
    let before = tree
        .check_text_whole(&finding.path, &text)
        .ok_or_else(|| Error::Invalid("no rule runs on the file".into()))?;
    // The line a suppression for an earlier line also covers a finding from, such as the
    // first line of the start tag or raw string it is in (see `tx0_rule::covering_line`).
    let pack = tree.checker.reader(&finding.path);
    let parsed = pack.map(|p| (p.parse)(text.as_bytes()));
    let covering = |f: &tx0_diagnostics::Finding| {
        tx0_rule::covering_line(pack?, parsed.as_ref()?, &lines, f.span.start, line_of(f))
    };
    // The findings that must remain after a suppression for line `at`: all but those of the
    // rule that it covers.
    let expected = |at: u32| {
        let mut kept: Vec<_> = before
            .findings
            .iter()
            .filter(|f| f.rule != finding.rule || (line_of(f) != at && covering(f) != Some(at)))
            .map(|f| (f.rule.clone(), f.identity))
            .collect();
        kept.sort();
        kept
    };
    // The first edit after which exactly the expected findings remain, with no new problems
    // with suppressions and no new syntax errors.
    let first_that_works = |candidates: Vec<(String, u32, String)>, expected: &[(String, Fingerprint)]| {
        candidates.into_iter().find(|(edited, _, _)| {
            let Some(after) = tree.check_text_whole(&finding.path, edited) else { return false };
            let mut remaining: Vec<_> = after.findings.iter().map(|f| (f.rule.clone(), f.identity)).collect();
            remaining.sort();
            remaining == expected
                && after.problems.len() <= before.problems.len()
                && (template || after.syntax_errors <= before.syntax_errors)
        })
    };

    // In Markdown a comment in a code block would show as text.
    let markdown = finding
        .path
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"));
    let places = |at: u32| {
        if markdown && in_markdown_code(&text, at) {
            Vec::new()
        } else {
            places(&text, &lines, at, &syntax, &finding.rule, &rest)
        }
    };
    let mut found = first_that_works(places(line), &expected(line));
    // Where no comment can stand on the finding's line or above it, inside a start tag or a
    // raw string over several lines, a suppression for the line it starts on covers it.
    if found.is_none()
        && let Some(first) = covering(finding)
    {
        found = first_that_works(places(first), &expected(first));
    }
    if let Some((edited, at, comment)) = found {
        let now = fs::read(&file).map_err(|e| Error::Io(file.clone(), e))?;
        if now != text.as_bytes() {
            return Err(Error::Invalid(format!(
                "{} changed while the suppression was placed; nothing was written, suppress {id} again",
                finding.path
            )));
        }
        atomic::replace(&file, edited.as_bytes(), true).map_err(|e| Error::Io(file.clone(), e))?;
        tree.sync();
        return Ok(Suppressed { id, path: finding.path.clone(), line: at, comment });
    }
    // No comment suppresses the finding alone. Advise only what was checked to work: a
    // suppression of the rule in the whole file, or else an override in tx0.toml.
    let file_wide = format!("tx0: ignore-file[{}]{rest}", finding.rule);
    let mut others: Vec<_> = before
        .findings
        .iter()
        .filter(|f| f.rule != finding.rule)
        .map(|f| (f.rule.clone(), f.identity))
        .collect();
    others.sort();
    // Nothing goes before the front matter of a Markdown file.
    let wide = if markdown && text.starts_with("---") {
        None
    } else {
        first_that_works(places_for_file(&text, &lines, &syntax, &file_wide), &others)
    };
    tree.sync();
    let advice = match wide {
        Some((_, at, comment)) => {
            format!("a suppression of {} in the whole file works, as line {at}: `{comment}`", finding.rule)
        }
        None => format!(
            "turn the rule off for the file in tx0.toml with an [[overrides]] entry: paths = [\"{}\"] and rules = {{ \"{}\" = \"off\" }}",
            finding.path, finding.rule
        ),
    };
    Err(Error::Invalid(format!("found no place for a suppression of {id} that suppresses only it; {advice}")))
}

/// Whether the zero-based `line` of Markdown is in a fenced or an indented code block.
fn in_markdown_code(text: &str, line: u32) -> bool {
    let mut fenced = false;
    for (n, l) in text.lines().enumerate() {
        if n == line as usize {
            return fenced || l.starts_with("    ") || l.starts_with('\t');
        }
        let t = l.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
        }
    }
    fenced
}

/// Edits that put a suppression of the whole file on a line of its own: at the top, or
/// after the first line, which may have to stay first (`#!`, `<?xml`, `<!doctype`).
fn places_for_file(
    text: &str,
    lines: &LineIndex,
    syntax: &CommentSyntax,
    directive: &str,
) -> Vec<(String, u32, String)> {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = Vec::new();
    if !syntax.has_comments() {
        return out;
    }
    for comment in [Some(syntax.comment(directive)), syntax.block_comment(directive)].into_iter().flatten() {
        out.push((format!("{comment}{newline}{text}"), 1, comment.clone()));
        if let Some((_, end)) = lines.line_range(0) {
            let end = end as usize;
            let rest = if end < text.len() { &text[end + 1..] } else { "" };
            let first = text[..end].strip_suffix('\r').unwrap_or(&text[..end]);
            out.push((format!("{first}{newline}{comment}{newline}{rest}"), 2, comment.clone()));
        }
    }
    out
}

/// The edits that could suppress `rule` on the zero-based `line`, in the order they are
/// tried, each as the edited text, the one-based line of the comment and the comment.
///
/// Added to a suppression with the same reason and date (`rest`) on the line above, or at
/// the end of the line; a new comment on a line above; a comment added to the comments on
/// the line above, when that line holds a suppression with another reason; a comment at the
/// end of the line. In JSX a comment between elements is `{/* ... */}`.
fn places(
    text: &str,
    lines: &LineIndex,
    line: u32,
    syntax: &CommentSyntax,
    rule: &str,
    rest: &str,
) -> Vec<(String, u32, String)> {
    if !syntax.has_comments() {
        return Vec::new();
    }
    let directive = format!("tx0: ignore[{rule}]{rest}");
    let range = |line: u32| lines.line_range(line).map(|(start, end)| (start as usize, end as usize));
    let (start, end) = range(line).unwrap_or((0, 0));
    let code = text[start..end].strip_suffix('\r').unwrap_or(&text[start..end]);
    let code_end = start + code.len();
    let indent: String = code.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let above = line.checked_sub(1).and_then(range).map(|(s, e)| {
        let e = if text[s..e].ends_with('\r') { e - 1 } else { e };
        (s, e)
    });
    let replace = |from: usize, to: usize, with: &str| format!("{}{with}{}", &text[..from], &text[to..]);

    let mut out = Vec::new();
    // Added to a suppression with the same reason, above or on the line.
    for (at, place) in [(line, above), (line + 1, Some((start, code_end)))] {
        let Some((from, to)) = place else { continue };
        if let Some(merged) = merge(&text[from..to], syntax, rule, rest) {
            out.push((replace(from, to, &merged), at, merged.trim().to_owned()));
        }
    }
    let newline = if text[end..].starts_with('\n') && text[..end].ends_with('\r') { "\r\n" } else { "\n" };
    let own = [Some(syntax.comment(&directive)), syntax.jsx_comment(&directive)];
    for comment in own.iter().flatten() {
        out.push((replace(start, start, &format!("{indent}{comment}{newline}")), line + 1, comment.clone()));
    }
    if let Some((from, to)) = above
        && text[from..to].contains("tx0: ignore[")
    {
        let joined =
            [syntax.block_comment(&directive).map(|c| format!(" {c}")), syntax.jsx_comment(&directive)];
        for comment in joined.iter().flatten() {
            out.push((replace(to, to, comment), line, comment.trim().to_owned()));
        }
    }
    let after = [
        Some(format!(" {}", syntax.comment(&directive))),
        syntax.line.first().and(syntax.block_comment(&directive)).map(|c| format!(" {c}")),
        syntax.jsx_comment(&directive),
    ];
    for comment in after.iter().flatten() {
        out.push((replace(code_end, code_end, comment), line + 1, comment.trim().to_owned()));
    }
    out
}

/// `line` with `rule` added to a suppression in it that gives the same reason and date
/// (`rest`) and ends there, in any comment form of the language.
fn merge(line: &str, syntax: &CommentSyntax, rule: &str, rest: &str) -> Option<String> {
    const START: &str = "tx0: ignore[";
    let mut from = 0;
    while let Some(found) = line[from..].find(START) {
        let list = from + found + START.len();
        from = list;
        let Some(close) = line[list..].find(']').map(|c| list + c) else { continue };
        let rules = &line[list..close];
        let Some(tail) = line[close + 1..].strip_prefix(rest) else { continue };
        let tail = tail.trim_start();
        let ends = tail.is_empty() || syntax.block.iter().any(|(_, end)| tail.starts_with(end));
        if ends && !rules.split(',').any(|r| r.trim() == rule) {
            return Some(format!("{}{rules}, {rule}{}", &line[..list], &line[close..]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_wide_suppression_goes_first_or_after_the_first_line() {
        let text = "#!/bin/sh\r\necho\r\n";
        let lines = LineIndex::new(text);
        let places = places_for_file(text, &lines, &tx0_rule::comments::HASH, "tx0: ignore-file[a/b:c]");
        let edited: Vec<&str> = places.iter().map(|(t, _, _)| t.as_str()).collect();
        assert_eq!(
            edited,
            [
                "# tx0: ignore-file[a/b:c]\r\n#!/bin/sh\r\necho\r\n",
                "#!/bin/sh\r\n# tx0: ignore-file[a/b:c]\r\necho\r\n"
            ]
        );
        assert!(places_for_file(text, &lines, &tx0_rule::comments::NONE, "x").is_empty());
    }
}
