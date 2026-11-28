use tx0_c::kind::{AMP2, BANG, BINARY_EXPR, EQ2, GT, GT_EQ, LT, LT_EQ, NEQ, PIPE2, PREFIX_EXPR, SWITCH_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{operation, unparen};

/// `switch (mode == FAST)`: the controlling expression is a comparison, a negation or a
/// logical operation, so it is 0 or 1, and `case` labels for other values never match.
/// Usually the comparison slipped in from an `if`.
pub(crate) struct SwitchOnBoolean(RuleInfo);

impl SwitchOnBoolean {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-on-boolean",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `switch` selects on a comparison or a logical expression, which has only two values",
        ))
    }
}

impl Default for SwitchOnBoolean {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchOnBoolean {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(SWITCH_STMT).collect();
        for switch in found {
            let Some(condition) = switch.first_child() else { continue };
            let inner = unparen(condition);
            let boolean = match inner.kind() {
                k if k == BINARY_EXPR => operation(inner)
                    .is_some_and(|o| [EQ2, NEQ, LT, GT, LT_EQ, GT_EQ, AMP2, PIPE2].contains(&o.op())),
                k if k == PREFIX_EXPR => inner.first_token().is_some_and(|t| t.kind() == BANG),
                _ => false,
            };
            if !boolean || crate::syntax::has_directive(condition) {
                continue;
            }
            cx.report(condition, "this `switch` selects on a value that is 0 or 1").emit();
        }
    }
}
