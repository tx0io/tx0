use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{BREAK_STMT, CASE_CLAUSE, COLON, COMM_CLAUSE, IDENT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// `case x: f(); break`: a case of a `switch` or `select` ends by itself, so a `break`
/// without a label as its last statement does nothing. A case whose only statement is
/// `break` is left alone, since that is a common way to say that it does nothing on purpose.
///
/// The fix removes the statement, with its line when nothing else is on it.
pub(crate) struct RedundantBreak(RuleInfo);

impl RedundantBreak {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-break",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `break` ends a case that would end anyway",
        ))
    }
}

impl Default for RedundantBreak {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantBreak {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        for clause in tree.root().descendants().filter(|n| n.kind() == CASE_CLAUSE || n.kind() == COMM_CLAUSE)
        {
            let Some(colon) = clause.child_token(COLON) else { continue };
            let body: Vec<SyntaxNode<'_>> =
                clause.children().filter(|n| n.text_range().start >= colon.text_range().end).collect();
            let [.., _, last] = body.as_slice() else { continue };
            if last.kind() != BREAK_STMT || last.child_token(IDENT).is_some() {
                continue;
            }
            let range = last.text_range();
            let span = removal(cx.text(), range.start as usize, range.end as usize);
            let mut report = cx.report(*last, "this `break` is redundant: a case ends by itself");
            if let Some(span) = span {
                let edit = Edit { span, replacement: String::new() };
                report = report.fix(Applicability::Safe, "remove the `break`", vec![edit]);
            }
            report.emit();
        }
    }
}

/// What to remove for the statement at `start..end`: its whole line if nothing else is on
/// it, else the statement and the blanks that separate it from the rest of the line. A
/// comment after it stays. `None` if code or a block comment follows on the same line.
fn removal(text: &str, start: usize, end: usize) -> Option<Span> {
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[end..].find('\n').map_or(text.len(), |i| end + i);
    let before = &text[line_start..start];
    let after = &text[end..line_end];
    let span = match (before.trim().is_empty(), after.trim()) {
        (true, "") => (line_start, (line_end + 1).min(text.len())),
        (_, rest) if !rest.is_empty() && !rest.starts_with("//") => return None,
        (true, _) => (start, line_end - after.trim_start().len()),
        (false, _) => (line_start + before.trim_end().len(), end),
    };
    Some(Span::new(u32::try_from(span.0).ok()?, u32::try_from(span.1).ok()?))
}
