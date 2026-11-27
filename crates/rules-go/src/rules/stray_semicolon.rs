use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{FOR_CLAUSE, IF_STMT, R_BRACE, SEMICOLON, SWITCH_STMT, TYPE_SWITCH_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// `x := f();` at the end of a line: Go inserts the semicolon at the line break anyway, so
/// a written one is noise, a habit from other languages that `gofmt` removes.
///
/// A written semicolon is reported when the next token is on a later line or is the closing
/// brace of the block. Semicolons that separate statements on one line, and those of
/// `for` clauses, are left alone. The fix deletes the semicolon and is safe.
pub(crate) struct StraySemicolon(RuleInfo);

impl StraySemicolon {
    pub(crate) fn new() -> Self {
        Self(info(
            "stray-semicolon",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a statement or declaration ends in a semicolon that Go inserts by itself",
        ))
    }
}

impl Default for StraySemicolon {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StraySemicolon {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let root = tree.root();
        let text = cx.text().as_bytes();
        if !text.contains(&b';') {
            return;
        }
        let tokens: Vec<_> = root.tokens().filter(|t| !t.text().is_empty() || t.kind() == R_BRACE).collect();
        let mut found = Vec::new();
        for (i, token) in tokens.iter().enumerate() {
            if token.kind() != SEMICOLON || token.text() != b";" {
                continue;
            }
            let end = token.text_range().end as usize;
            let at_end = tokens.get(i + 1).is_none_or(|next| {
                let start = next.text_range().start as usize;
                next.kind() == R_BRACE || text.get(end..start).is_some_and(|gap| gap.contains(&b'\n'))
            });
            if !at_end {
                continue;
            }
            let Some(parent) = root.token_parent(token.id()) else { continue };
            if [FOR_CLAUSE, IF_STMT, SWITCH_STMT, TYPE_SWITCH_STMT].contains(&parent.kind()) {
                continue;
            }
            found.push((token.text_range(), parent));
        }
        for (range, parent) in found {
            let span = Span::new(range.start, range.end);
            cx.report_span(span, crate::symbol(parent), "this semicolon is inserted by Go anyway")
                .fix(
                    Applicability::Safe,
                    "remove the semicolon",
                    vec![Edit { span, replacement: String::new() }],
                )
                .emit();
        }
    }
}
