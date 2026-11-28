use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CASE_CLAUSE, DEFAULT_CLAUSE};

use super::{info, shape};

/// A `default` clause in the middle of a switch still only runs when no case matches, but
/// readers expect it at the end and may miss the cases after it, or take a fall through
/// into the next case for a mistake.
///
/// An empty `default` clause right before a case, as in `default: case Mode.Medium:`, shares
/// the body of that case on purpose and is left alone.
pub(crate) struct DefaultBeforeCase(RuleInfo);

impl DefaultBeforeCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "default-before-case",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "a `default` clause is followed by a `case` clause",
        ))
    }
}

impl Default for DefaultBeforeCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultBeforeCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DEFAULT_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(DEFAULT_CLAUSE) {
            // An empty `default` that falls into the next case shares that case's body,
            // which is a deliberate way to name the default case.
            if clause.first_child().is_none() {
                continue;
            }
            let mut after = std::iter::successors(clause.next_sibling(), |n| n.next_sibling());
            if !after.any(|n| n.kind() == CASE_CLAUSE) {
                continue;
            }
            let Some(keyword) = clause.first_token() else { continue };
            cx.report_span(
                shape::span_of(keyword),
                crate::symbol(clause),
                "`default` comes before other cases",
            )
            .emit();
        }
    }
}
