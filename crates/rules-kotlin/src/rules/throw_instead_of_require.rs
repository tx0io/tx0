use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `if (count < 0) throw IllegalArgumentException("negative")` is `require(count >= 0) {
/// "negative" }`, and the same with `IllegalStateException` is `check`. The standard functions
/// state the condition that must hold, and the compiler uses them for smart casts.
pub(crate) struct ThrowInsteadOfRequire(RuleInfo);

impl ThrowInsteadOfRequire {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-instead-of-require",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `if` throws `IllegalArgumentException` or `IllegalStateException`, which `require` and `check` say directly",
        ))
    }
}

impl Default for ThrowInsteadOfRequire {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowInsteadOfRequire {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IF_EXPR) {
            let (Some(then), None) = if_branches(node) else { continue };
            let thrown = if then.kind() == BLOCK {
                match statements(then).as_slice() {
                    [only] => *only,
                    _ => continue,
                }
            } else {
                then
            };
            if thrown.kind() != THROW_EXPR || !is_discarded(node) {
                continue;
            }
            let Some(call) = thrown.first_child().and_then(Call::of) else { continue };
            let function = match call.name() {
                Some("IllegalArgumentException") => "require",
                Some("IllegalStateException") => "check",
                _ => continue,
            };
            if call.callee.kind() != NAME_REF || call.arg_count() > 1 {
                continue;
            }
            let Some(condition) = if_condition(node) else { continue };
            cx.report(condition, format!("this `if` and `throw` say `{function}`"))
                .note(format!("use `{function}(...)` with the condition that must hold"))
                .emit();
        }
    }
}
