use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `requireNotNull(x)` and `checkNotNull(x)` check the same as `require(x != null)` and
/// `check(x != null)`, return the value as a non-null type, and say what the check is for.
pub(crate) struct NullCheckInRequire(RuleInfo);

impl NullCheckInRequire {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-check-in-require",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`require(x != null)` or `check(x != null)` is written where `requireNotNull` or `checkNotNull` also gives the value as non-null",
        ))
    }
}

impl Default for NullCheckInRequire {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullCheckInRequire {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let better = match call.name() {
                Some("require") => "requireNotNull",
                Some("check") => "checkNotNull",
                _ => continue,
            };
            if call.callee.kind() != NAME_REF || call.arg_count() != 1 {
                continue;
            }
            let Some(condition) = call.args().first().map(|a| unparen(*a)) else { continue };
            if condition.kind() != BINARY_EXPR || operator(condition).is_none_or(|op| op.kind() != NEQ) {
                continue;
            }
            let Some((left, right)) = operands(condition) else { continue };
            if !is_literal(right, &[NULL_KW]) && !is_literal(left, &[NULL_KW]) {
                continue;
            }
            let name = text(call.callee).to_owned();
            cx.report(node, format!("`{better}` says what `{name}(... != null)` checks and keeps the value"))
                .emit();
        }
    }
}
