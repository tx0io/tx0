use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `if (a) { if (b) { work() } }` is `if (a && b) { work() }` with one level less of nesting.
pub(crate) struct CollapsibleIf(RuleInfo);

impl CollapsibleIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "collapsible-if",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `if` without `else` holds only another `if` without `else`",
        ))
    }
}

impl Default for CollapsibleIf {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CollapsibleIf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IF_EXPR) {
            let (Some(then), None) = if_branches(node) else { continue };
            let inner = if then.kind() == BLOCK {
                let statements = statements(then);
                match statements.as_slice() {
                    [only] => *only,
                    _ => continue,
                }
            } else {
                then
            };
            if inner.kind() != IF_EXPR
                || if_branches(inner).1.is_some()
                || node.child_token(ELSE_KW).is_some()
            {
                continue;
            }
            if !is_discarded(node) {
                continue;
            }
            let Some(condition) = if_condition(inner) else { continue };
            cx.report(condition, "this `if` can be merged with the enclosing one")
                .note("combine the conditions with `&&`")
                .emit();
        }
    }
}
