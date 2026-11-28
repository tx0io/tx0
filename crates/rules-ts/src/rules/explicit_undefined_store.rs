use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::ASSIGN_EXPR;

use super::info;
use crate::scope::Scopes;
use crate::syntax::operation;

/// `undefined` is what JavaScript gives for missing values. Assigning it by hand blurs the
/// difference between "never set" and "cleared", which `null` expresses, and an assigned
/// property still shows up in `Object.keys` and `in`, where `delete` removes it.
///
/// Reported are assignments whose value is the global `undefined`.
pub(crate) struct ExplicitUndefinedStore(RuleInfo);

impl ExplicitUndefinedStore {
    pub(crate) fn new() -> Self {
        Self(info(
            "explicit-undefined-store",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a variable or property is assigned `undefined` explicitly",
        ))
    }
}

impl Default for ExplicitUndefinedStore {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExplicitUndefinedStore {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("undefined") {
            return;
        }
        let scopes = Scopes::of(cx);
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.operator == "=") else { continue };
            if scopes.global(op.right) == Some("undefined") {
                cx.report(assign, "this assigns `undefined` explicitly").emit();
            }
        }
    }
}
