use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// `TODO()` marks code that is not written yet and throws `NotImplementedError` when reached.
/// Left in code that runs, it fails at run time where the compiler said nothing.
pub(crate) struct TodoCall(RuleInfo);

impl TodoCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "todo-call",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`TODO()` is called, which throws `NotImplementedError` when the code runs",
        ))
    }
}

impl Default for TodoCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TodoCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF
                || call.name() != Some("TODO")
                || scopes.var_of(call.callee).is_some()
            {
                continue;
            }
            cx.report(node, "`TODO()` throws `NotImplementedError` when this code runs").emit();
        }
    }
}
