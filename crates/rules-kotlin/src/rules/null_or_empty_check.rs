use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `x == null || x.isEmpty()` and `x == null || x.isBlank()` are what `isNullOrEmpty()` and
/// `isNullOrBlank()` do.
pub(crate) struct NullOrEmptyCheck(RuleInfo);

impl NullOrEmptyCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-or-empty-by-hand",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`x == null || x.isEmpty()` spells out `isNullOrEmpty()`",
        ))
    }
}

impl Default for NullOrEmptyCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullOrEmptyCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            if operator(node).is_none_or(|op| op.kind() != PIPE2) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            let left = unparen(left);
            if left.kind() != BINARY_EXPR || operator(left).is_none_or(|op| op.kind() != EQ2) {
                continue;
            }
            let Some((value, null)) = operands(left) else { continue };
            if !is_literal(null, &[NULL_KW]) || value.kind() != NAME_REF {
                continue;
            }
            let Some(call) = Call::of(unparen(right)) else { continue };
            let combined = match call.name() {
                Some("isEmpty") => "isNullOrEmpty",
                Some("isBlank") => "isNullOrBlank",
                _ => continue,
            };
            if call.arg_count() != 0
                || call.callee.kind() != DOT_EXPR
                || call.receiver().is_none_or(|r| !same_tokens(r, value))
            {
                continue;
            }
            let replacement = format!("{}.{combined}()", text(value));
            cx.report(node, format!("`{combined}()` says this by name"))
                .fix(
                    Applicability::Safe,
                    format!("use `{combined}()`"),
                    vec![tx0_rule::replace(node, replacement)],
                )
                .emit();
        }
    }
}
