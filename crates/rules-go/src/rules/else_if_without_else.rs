use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_go::kind::{IF_KW, IF_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::If;

/// `if a { ... } else if b { ... }` with no final `else`: when a chain tests several
/// conditions, the case where none holds is easy to forget, and a reader cannot tell
/// whether it was. A final `else`, even one with only a comment, says that it was
/// considered.
///
/// Reported is the last `if` of a chain with at least one `else if` and no final `else`.
/// Many chains do nothing in the remaining case by design, so the rule runs only when
/// every rule is enabled.
pub(crate) struct ElseIfWithoutElse(RuleInfo);

impl ElseIfWithoutElse {
    pub(crate) fn new() -> Self {
        Self(info(
            "else-if-without-else",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "an if-else-if chain has no final `else` for the case where no condition holds",
        ))
    }
}

impl Default for ElseIfWithoutElse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ElseIfWithoutElse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            // Only the heads of chains.
            if stmt.parent().is_some_and(|p| p.kind() == IF_STMT) {
                continue;
            }
            let mut last = stmt;
            let mut links = 0;
            while let Some(next) = If::of(last).and_then(|p| p.otherwise).filter(|o| o.kind() == IF_STMT) {
                last = next;
                links += 1;
            }
            let open = If::of(last).is_some_and(|p| p.otherwise.is_none());
            if links == 0 || !open {
                continue;
            }
            let Some(keyword) = last.child_token(IF_KW) else { continue };
            let range = keyword.text_range();
            let symbol = crate::symbol(last);
            cx.report_span(
                Span::new(range.start, range.end),
                symbol,
                "this if-else-if chain has no final `else`",
            )
            .note("add an `else` that handles, or explains, the remaining case")
            .emit();
        }
    }
}
