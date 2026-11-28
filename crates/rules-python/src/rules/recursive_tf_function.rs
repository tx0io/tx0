use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, NAME};
use tx0_rule::{Context, Rule};

use crate::api::functions_decorated;
use crate::defs::{name, own_nodes};

use super::info;

/// Tracing a `tf.function` runs its Python body once to build a graph; a call to itself starts
/// the trace again without end, and TensorFlow reports an error or traces forever. Recursion
/// in a graph is written with `tf.while_loop` or as a loop.
pub(crate) struct RecursiveTfFunction(RuleInfo);

impl RecursiveTfFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "recursive-tf-function",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a function compiled with `tf.function` calls itself, which TensorFlow cannot trace",
        ))
    }
}

impl Default for RecursiveTfFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RecursiveTfFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("function") {
            return;
        }
        let mut scopes = None;
        for def in functions_decorated(cx, &mut scopes, &["tensorflow.function"]) {
            let Some(own) = name(def) else { continue };
            for call in own_nodes(def).filter(|n| n.kind() == CALL_EXPR) {
                let callee = call.first_child();
                if callee.is_some_and(|c| c.kind() == NAME && c.text() == own) {
                    cx.report(call, "this `tf.function` calls itself, which cannot be traced").emit();
                }
            }
        }
    }
}
