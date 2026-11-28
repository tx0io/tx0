use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{OBJECT_EXPR, SPREAD_ELEMENT};

use super::info;
use crate::syntax::{operation, unparen};

/// Spreading `null` or `undefined` into an object literal adds nothing and does not
/// throw, so `{ ...(options || {}) }` is the same as `{ ...options }`.
///
/// Reported are spread elements in object literals whose argument is `x || {}` or
/// `x ?? {}`.
pub(crate) struct SpreadFallbackObject(RuleInfo);

impl SpreadFallbackObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "spread-fallback-object",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an object spread falls back to `{}` with `||` or `??`, which spreading `null` or `undefined` does by itself",
        ))
    }
}

impl Default for SpreadFallbackObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SpreadFallbackObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("...") {
            return;
        }
        for spread in cx.nodes_of(SPREAD_ELEMENT) {
            if spread.parent().is_none_or(|p| p.kind() != OBJECT_EXPR) {
                continue;
            }
            let Some(op) = spread.first_child().map(unparen).and_then(operation) else { continue };
            let empty = unparen(op.right);
            if matches!(op.operator, "||" | "??")
                && empty.kind() == OBJECT_EXPR
                && empty.children().next().is_none()
            {
                cx.report(
                    spread,
                    "spreading `null` or `undefined` adds nothing, so the fallback `{}` is not needed",
                )
                .emit();
            }
        }
    }
}
