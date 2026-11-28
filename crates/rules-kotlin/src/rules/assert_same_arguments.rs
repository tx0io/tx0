use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `assertEquals(result, result)` checks nothing: whatever `result` is, it equals itself.
/// The test meant to compare with an expected value.
pub(crate) struct AssertSameArguments(RuleInfo);

impl AssertSameArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-on-same-expression",
            Tier::Default,
            Level::Warning,
            &["bug", "test"],
            "an assertion compares an expression with itself, so it always passes or always fails",
        ))
    }
}

impl Default for AssertSameArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertSameArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if !matches!(
                call.name(),
                Some("assertEquals" | "assertNotEquals" | "assertSame" | "assertNotSame")
            ) {
                continue;
            }
            let args = call.args();
            let (Some(a), Some(b)) = (args.first(), args.get(1)) else { continue };
            if args.len() > 3 || !same_tokens(*a, *b) || may_vary(*a) {
                continue;
            }
            cx.report(node, format!("`{}` is compared with itself", one_line(*a))).emit();
        }
    }
}
