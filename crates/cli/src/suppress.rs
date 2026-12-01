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

/// How the language of a file writes comments; files of no language take `#`, except JSON,
/// which has no comments.
pub(crate) fn syntax(tree: &Tree<'_>, path: &str) -> CommentSyntax {
    let syntax = tree.checker.reader(path).map_or(tx0_rule::comments::TEXT, |p| p.comments);
    let json = path.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("json"));
    if json && syntax == tx0_rule::comments::TEXT { tx0_rule::comments::NONE } else { syntax }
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
    let syntax = syntax(tree, &finding.path);
    let until = until.map_or(String::new(), |d| format!(" until={d}"));
    let rest = format!(" reason=\"{reason}\"{until}");

    let lines = LineIndex::new(&text);
    let line = lines.position(&text, finding.span.start).line;
    let line_of = |f: &tx0_diagnostics::Finding| lines.position(&text, f.span.start).line;

    // With the second phase: a finding that follows values must be there before and gone
    // after, like any other.
    let before = tree
        .check_text_whole(&finding.path, &text)
        .ok_or_else(|| Error::Invalid("no rule runs on the file".into()))?;
    // The findings that must remain after an edit: all but those of the rule on the lines
    // the suppression covers, which a suppression covers alike.
    let expected = |covered: &dyn Fn(u32) -> bool| {
        let mut kept: Vec<_> = before
            .findings
            .iter()
            .filter(|f| f.rule != finding.rule || !covered(line_of(f)))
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
                && after.syntax_errors <= before.syntax_errors
        })
    };

    let mut found = first_that_works(
        places(&text, &lines, line, &syntax, &finding.rule, &rest),
        &expected(&|l| l == line),
    );
    // Inside a token over several lines, such as a raw string, no comment can stand: a
    // suppression of the line the token starts on covers it.
    let token = tree.checker.reader(&finding.path).and_then(|pack| token_lines(pack, &text, &lines, finding));
    if found.is_none()
        && let Some((first, last)) = token
    {
        found = first_that_works(
            places(&text, &lines, first, &syntax, &finding.rule, &rest),
            &expected(&|l| l == first || (l > first && l <= last)),
        );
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
    let wide = first_that_works(places_for_file(&text, &lines, &syntax, &file_wide), &expected(&|_| true));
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

/// The first and last line of the token over several lines that `finding` starts inside,
/// such as a raw string, from a parse of `text`.
fn token_lines(
    pack: &tx0_rule::LanguagePack,
    text: &str,
    lines: &LineIndex,
    finding: &tx0_diagnostics::Finding,
) -> Option<(u32, u32)> {
    if pack.language.name == "text" {
        return None;
    }
    let parsed = (pack.parse)(text.as_bytes());
    if parsed.tokens().is_empty() {
        return None;
    }
    let range = parsed.token_at_offset(finding.span.start).text_range();
    let first = lines.line_column(range.start).0;
    let last = lines.line_column(range.end).0;
    (range.start < finding.span.start && first < lines.line_column(finding.span.start).0)
        .then_some((first, last))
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
