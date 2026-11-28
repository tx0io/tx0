use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::BINARY_EXPR;

use super::info;
use crate::scope::Scopes;
use crate::syntax::operation;

/// `x instanceof Array` is false for arrays from another frame or realm, and
/// `"a" instanceof String` is false because primitives are not instances of their wrappers.
/// `Array.isArray` and `typeof` test the value itself.
///
/// Reported are `instanceof` tests whose right side is the global `Array`, `String`,
/// `Number`, `Boolean`, `Symbol` or `BigInt`.
pub(crate) struct RealmSensitiveInstanceof(RuleInfo);

impl RealmSensitiveInstanceof {
    pub(crate) fn new() -> Self {
        Self(info(
            "realm-sensitive-instanceof",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`instanceof` tests for `Array` or a primitive wrapper, which fails across realms or for primitives",
        ))
    }
}

impl Default for RealmSensitiveInstanceof {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RealmSensitiveInstanceof {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("instanceof") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.operator == "instanceof") else { continue };
            let Some(global) = scopes.global(op.right) else { continue };
            let advice = match global {
                "Array" => "`Array.isArray` also recognizes arrays from other realms",
                "String" | "Number" | "Boolean" | "Symbol" | "BigInt" => {
                    "primitives are not instances of their wrapper; `typeof` tests them"
                }
                _ => continue,
            };
            cx.report(expr, advice).emit();
        }
    }
}
