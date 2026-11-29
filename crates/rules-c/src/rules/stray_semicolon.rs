use tx0_c::kind::{COMPOUND_STMT, EMPTY_STMT, SEMICOLON};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `x = 1;;`: the second semicolon is an empty statement that does nothing. It does no
/// harm by itself, but it reads like the leftover of an edit and makes a reader look for
/// a statement that is not there. The fix removes it.
pub(crate) struct StraySemicolon(RuleInfo);

impl StraySemicolon {
    pub(crate) fn new() -> Self {
        Self(info(
            "stray-semicolon",
            Tier::All,
            Level::Warning,
            &["style"],
            "a second semicolon after a statement makes an empty statement",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPOUND_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for block in cx.nodes_of(COMPOUND_STMT) {
            for stmt in block.children().filter(|c| c.kind() == EMPTY_STMT) {
                let Some(token) = stmt.first_token() else { continue };
                let Some(previous) = token.prev_token() else { continue };
                if previous.kind() != SEMICOLON || previous.text_range().end != token.text_range().start {
                    continue;
                }
                let range = token.text_range();
                cx.report(stmt, "this semicolon is an empty statement")
                    .fix(
                        Applicability::Safe,
                        "remove the semicolon",
                        vec![Edit { span: Span::new(range.start, range.end), replacement: String::new() }],
                    )
                    .emit();
            }
        }
    }
}
