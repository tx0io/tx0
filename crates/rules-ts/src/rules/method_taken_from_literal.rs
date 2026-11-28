use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, CALL_EXPR, LITERAL, OBJECT_EXPR};

use super::info;
use crate::syntax::{callee, member, unparen};

/// `[].slice.call(args)` creates an empty array only to reach `slice`. Reading it from
/// `Array.prototype`, or using `Array.from` and spread, says where the method comes from
/// without the throwaway object.
///
/// Reported are `call` and `apply` on a method of an array literal, object literal or
/// string literal.
pub(crate) struct MethodTakenFromLiteral(RuleInfo);

impl MethodTakenFromLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "method-taken-from-literal",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a method is borrowed from a new literal, as `[].slice.call(...)`, instead of from its prototype",
        ))
    }
}

impl Default for MethodTakenFromLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MethodTakenFromLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".call(") && !cx.text().contains(".apply(") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((method, "call" | "apply")) = callee(call).and_then(member) else { continue };
            let Some((owner, name)) = member(method) else { continue };
            let owner = unparen(owner);
            if [ARRAY_EXPR, OBJECT_EXPR].contains(&owner.kind())
                || (owner.kind() == LITERAL && crate::syntax::string_constant(owner).is_some())
            {
                cx.report(
                    method,
                    format!("`{name}` is taken from a new literal instead of from its prototype"),
                )
                .emit();
            }
        }
    }
}
