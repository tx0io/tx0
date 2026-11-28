use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, FUNCTION_DEF, IF_STMT};
use tx0_rule::{Context, Rule};

use crate::api::{callee, functions_decorated};
use crate::defs::own_nodes;

use super::info;

/// TensorFlow allows variables to be created only on the first trace of a `tf.function`; a
/// `tf.Variable(...)` in its body that runs again raises `ValueError`. Variables are created
/// outside, or once behind a test such as `if self.v is None`, which is not reported.
pub(crate) struct VariableInTfFunction(RuleInfo);

impl VariableInTfFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "variable-in-tf-function",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function compiled with `tf.function` creates a `tf.Variable` on every call",
        ))
    }
}

impl Default for VariableInTfFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VariableInTfFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("Variable") {
            return;
        }
        let mut scopes = None;
        for def in functions_decorated(cx, &mut scopes, &["tensorflow.function"]) {
            let Some(scopes) = scopes.as_ref() else { continue };
            for call in own_nodes(def).filter(|n| n.kind() == CALL_EXPR) {
                if callee(scopes, call).as_deref() != Some("tensorflow.Variable") || guarded(call) {
                    continue;
                }
                cx.report(call, "a `tf.Variable` made here is created again whenever the function runs")
                    .emit();
            }
        }
    }
}

/// Whether a call is inside an `if` that tests for `None`, the usual way to create a
/// variable only once.
fn guarded(call: tx0_syntax::SyntaxNode<'_>) -> bool {
    call.ancestors()
        .take_while(|a| a.kind() != FUNCTION_DEF)
        .filter(|a| a.kind() == IF_STMT)
        .any(|stmt| stmt.first_child().is_some_and(|c| c.text().windows(4).any(|w| w == b"None")))
}
