use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{EXPR_STMT, OBJECT_CREATION};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::{type_child, type_text};

/// A statement `new ArgumentException("...");` builds an exception and discards it: the
/// `throw` was forgotten, and the code goes on as if the check had passed.
pub(crate) struct ExceptionNotThrown(RuleInfo);

impl ExceptionNotThrown {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-not-thrown",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an exception is created and then dropped without being thrown",
        ))
    }
}

impl Default for ExceptionNotThrown {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptionNotThrown {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(expr) = stmt.first_child() else { continue };
            if expr.kind() != OBJECT_CREATION {
                continue;
            }
            let Some(name) = type_child(expr).map(type_text) else { continue };
            let simple = name.rsplit('.').next().unwrap_or(&name);
            if simple.ends_with("Exception") {
                cx.report(expr, format!("a `{simple}` is created but not thrown"))
                    .note("add `throw`, or remove the statement")
                    .emit();
            }
        }
    }
}
