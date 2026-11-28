use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, is_builtin_call, spreads};

/// `s = append(s)`: with no values after the slice, `append` returns the slice unchanged,
/// so the statement does nothing. Usually the value to append was forgotten, or `...` is
/// missing after a second slice that was dropped in an edit.
///
/// The call must be of the builtin `append` with exactly one argument and no `...`.
pub(crate) struct AppendNothing(RuleInfo);

impl AppendNothing {
    pub(crate) fn new() -> Self {
        Self(info(
            "append-nothing",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`append` is called with a slice and nothing to append",
        ))
    }
}

impl Default for AppendNothing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AppendNothing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !is_builtin_call(&scopes, call, "append") || arguments(call).len() != 1 || spreads(call) {
                continue;
            }
            cx.report(call, "`append` with nothing to append returns the slice unchanged").emit();
        }
    }
}
