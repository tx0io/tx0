use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// On the JVM, Kotlin's `assert` only runs when the program is started with `-ea`, which
/// production setups rarely do. A check that matters is written with `check` or `require`.
/// Test files are left out.
pub(crate) struct AssertInProduction(RuleInfo);

impl AssertInProduction {
    pub(crate) fn new() -> Self {
        Self(info(
            "jvm-assert-call",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`assert` is called, which the JVM skips unless assertions are enabled with `-ea`",
        ))
    }
}

impl Default for AssertInProduction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertInProduction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path().to_ascii_lowercase();
        if path.contains("test") {
            return;
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            // Helpers named `assert` that take only a lambda are not the standard function.
            if call.name() != Some("assert") || call.callee.kind() != NAME_REF || call.arg_count() == 0 {
                continue;
            }
            cx.report(call.callee, "`assert` does nothing unless the JVM runs with `-ea`")
                .note("use `check` or `require` for checks that must run")
                .emit();
        }
    }
}
