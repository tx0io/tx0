use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use crate::text::Lines;

use super::info;

/// `# TODO: handle timeouts`, `# FIXME`: a note about unfinished work. Listing them keeps
/// them from being forgotten; this rule is in the strict tier for projects that want such
/// notes tracked in an issue instead.
///
/// Reported are comments in which `TODO`, `FIXME` or `XXX` stands as a word in capitals.
pub(crate) struct TodoComment(RuleInfo);

impl TodoComment {
    pub(crate) fn new() -> Self {
        Self(info(
            "todo-comment",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a comment marks unfinished work with `TODO`, `FIXME` or `XXX`",
        ))
    }
}

impl Default for TodoComment {
    fn default() -> Self {
        Self::new()
    }
}

const MARKERS: &[&str] = &["TODO", "FIXME", "XXX"];

/// The marker a comment holds as a word, if any.
fn marker(comment: &str) -> Option<&'static str> {
    comment
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|word| MARKERS.iter().find(|m| **m == word).copied())
}

impl Rule for TodoComment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !MARKERS.iter().any(|m| cx.text().contains(m)) {
            return;
        }
        let lines = Lines::of(cx);
        let tree = cx.tree();
        let mut found = Vec::new();
        for comment in lines.comments() {
            let text = cx.text().get(comment.start as usize..comment.end as usize).unwrap_or("");
            if let Some(marker) = marker(text) {
                found.push((Span::new(comment.start, comment.end), marker, tree.token(comment.token)));
            }
        }
        for (span, marker, token) in found {
            cx.report_span(
                span,
                crate::symbol(token.parent()),
                format!("a `{marker}` note marks unfinished work"),
            )
            .emit();
        }
    }
}
