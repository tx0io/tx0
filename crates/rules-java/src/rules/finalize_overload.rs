use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::METHOD_DECL;

use crate::decl;

/// The garbage collector calls `protected void finalize()` without parameters. A method
/// `finalize(int)` or `int finalize()` only shares the name: it is never called for
/// cleanup, and readers take it for a finalizer.
///
/// Reported is a method named `finalize` with parameters, or without parameters but with a
/// result.
pub(crate) struct FinalizeOverload(RuleInfo);

impl FinalizeOverload {
    pub(crate) fn new() -> Self {
        Self(info(
            "finalize-overload",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a method named finalize has parameters or a result, so the runtime never calls it",
        ))
    }
}

impl Default for FinalizeOverload {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinalizeOverload {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if decl::name(method) != Some(b"finalize") {
                continue;
            }
            if !decl::parameters(method).is_empty() || !decl::returns_void(method) {
                let node = method.child(tx0_java::kind::NAME).unwrap_or(method);
                found.push((
                    node,
                    "this `finalize` does not override `Object.finalize()`, so the runtime never calls it",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
