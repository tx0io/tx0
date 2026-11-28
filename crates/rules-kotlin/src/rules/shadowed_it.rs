use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{Scopes, VarKind};

/// In `items.map { it.children.filter { it.visible } }` the inner `it` hides the outer one,
/// and a reader has to count braces to know which element is meant. Naming one of the
/// parameters makes it plain. Reported when the outer lambda's `it` is also used.
pub(crate) struct ShadowedIt(RuleInfo);

impl ShadowedIt {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-implicit-it",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a lambda uses the implicit `it` inside another lambda that has an implicit `it` too",
        ))
    }
}

impl Default for ShadowedIt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShadowedIt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for var in scopes.vars() {
            if var.kind != VarKind::ImplicitIt || var.reads.is_empty() {
                continue;
            }
            let inner = scopes.node(var.decl);
            let outer = inner.ancestors().find(|a| a.kind() == LAMBDA_EXPR);
            let Some(outer) = outer else { continue };
            let outer_used = scopes
                .declared_by(outer)
                .is_some_and(|v| v.kind == VarKind::ImplicitIt && !v.reads.is_empty());
            if !outer_used {
                continue;
            }
            let Some(first) = var.reads.first() else { continue };
            cx.report(scopes.node(*first), "this `it` hides the `it` of the enclosing lambda")
                .note("name the parameter of one of the lambdas")
                .emit();
        }
    }
}
