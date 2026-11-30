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
    let tree = Tree::open(&target.root, &checker, context, &crate::check::Choice::default())?;
    let done = suppress(&tree, id, reason, until)?;
    writeln!(out, "suppressed {} at {}:{}: {}", done.id, done.path, done.line, done.comment)
        .map_err(Error::output)
}

/// How the language of a file writes comments; files of no language take `#`.
pub(crate) fn syntax(tree: &Tree<'_>, path: &str) -> CommentSyntax {
    tree.checker.reader(path).map_or(tx0_rule::comments::TEXT, |p| p.comments)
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
    let directive = format!("tx0: ignore[{}]{rest}", finding.rule);

    let lines = LineIndex::new(&text);
    let line = lines.position(&text, finding.span.start).line;
    let candidates = places(&text, &lines, line, &syntax, &finding.rule, &rest);

    let before = tree
        .check_text(&finding.path, &text)
        .ok_or_else(|| Error::Invalid("no rule runs on the file".into()))?;
    // A suppression applies to a rule on a line, so it also covers other findings of the
    // rule on the same line.
    let mut expected: Vec<_> = before
        .findings
        .iter()
        .filter(|f| f.rule != finding.rule || lines.position(&text, f.span.start).line != line)
        .map(|f| (&f.rule, f.identity))
        .collect();
    expected.sort();
    for (edited, at, comment) in candidates {
        let Some(after) = tree.check_text(&finding.path, &edited) else { continue };
        let mut remaining: Vec<_> = after.findings.iter().map(|f| (&f.rule, f.identity)).collect();
        remaining.sort();
        let ok = remaining == expected
            && after.problems.len() <= before.problems.len()
            && after.syntax_errors <= before.syntax_errors;
        if ok {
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
    }
    tree.sync();
    Err(Error::Invalid(format!(
        "found no place for a suppression of {id} that suppresses only it; add one by hand on the line above: {}",
        syntax.advice(&directive)
    )))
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
