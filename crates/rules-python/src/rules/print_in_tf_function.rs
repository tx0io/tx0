use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::functions_decorated;
use crate::defs::own_nodes;

use super::info;

/// The Python body of a `tf.function` runs only when TensorFlow traces it; later calls run the
/// graph, so a `print` shows up once, with symbolic tensors, and then never again.
/// `tf.print` becomes part of the graph and prints on every call.
pub(crate) struct PrintInTfFunction(RuleInfo);

impl PrintInTfFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "print-in-tf-function",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function compiled with `tf.function` calls `print`, which runs while tracing and not on each call",
        ))
    }
}

impl Default for PrintInTfFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrintInTfFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("print") {
            return;
        }
        let mut scopes = None;
        for def in functions_decorated(cx, &mut scopes, &["tensorflow.function"]) {
            let Some(scopes) = scopes.as_ref() else { continue };
            let calls: Vec<_> = own_nodes(def).filter(|n| n.kind() == CALL_EXPR).collect();
            for call in calls {
                if call.first_child().and_then(|c| scopes.builtin(c)) == Some("print") {
                    cx.report(
                        call,
                        "`print` runs only while this `tf.function` is traced; `tf.print` runs each call",
                    )
                    .emit();
                }
            }
        }
    }
}
