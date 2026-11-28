use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::EVAL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;

/// `eval($code)` runs a string as PHP code. Whatever reaches the string can do anything
/// the application can, the code escapes every tool that reads source, and almost every
/// use has a plain alternative. A string literal is left alone.
pub(crate) struct EvalCall(RuleInfo);

impl EvalCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "eval-call",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-95"],
            "a string built at run time is run with `eval`",
        ))
    }
}

impl Rule for EvalCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(EVAL_EXPR)
            .filter(|e| e.first_child().is_some_and(|a| crate::syntax::string_value(a).is_none()))
            .collect();
        for node in found {
            cx.report(node, "a string built at run time is run as PHP code")
                .note("anything that reaches the string runs with the application's rights; find a way without `eval`")
                .emit();
        }
    }
}
