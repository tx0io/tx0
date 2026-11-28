use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `assertEquals(true, done)` reads less directly than `assertTrue(done)`, and its failure
/// message says less.
pub(crate) struct AssertBooleanLiteral(RuleInfo);

impl AssertBooleanLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-equals-with-boolean",
            Tier::Recommended,
            Level::Warning,
            &["test", "style"],
            "`assertEquals` compares with `true` or `false`, which `assertTrue` and `assertFalse` say directly",
        ))
    }
}

impl Default for AssertBooleanLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertBooleanLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("assertEquals") || call.arg_count() != 2 {
                continue;
            }
            let args = call.args();
            let Some(literal) = args.iter().find(|a| is_literal(**a, &[TRUE_KW, FALSE_KW])) else { continue };
            let better = if text(*literal) == "true" { "assertTrue" } else { "assertFalse" };
            cx.report(call.callee, format!("`{better}` says this directly")).emit();
        }
    }
}
