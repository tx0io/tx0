use tx0_c::kind::{FOR_STMT, SEMICOLON};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `for (; n > 0;)` is a `while (n > 0)` loop written with the punctuation of a `for`
/// whose other parts were left out.
pub(crate) struct ForWithoutInitOrStep(RuleInfo);

impl ForWithoutInitOrStep {
    pub(crate) fn new() -> Self {
        Self(info(
            "for-without-init-or-step",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `for` loop has a condition but neither an initialization nor a step, which a `while` says more plainly",
        ))
    }
}

impl Default for ForWithoutInitOrStep {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForWithoutInitOrStep {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(FOR_STMT).collect();
        for stmt in found {
            // The tokens of the head: `for ( ; cond ; )`.
            let head: Vec<_> = stmt.elements().take_while(|e| e.kind() != tx0_c::kind::R_PAREN).collect();
            let shape: Vec<bool> = head.iter().skip(2).map(|e| e.kind() == SEMICOLON).collect();
            if shape != [true, false, true] {
                continue;
            }
            let Some(keyword) = stmt.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(stmt),
                "this `for` has only a condition; `while` says the same",
            )
            .emit();
        }
    }
}
