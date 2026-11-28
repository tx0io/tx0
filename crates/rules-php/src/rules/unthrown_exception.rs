use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{EXPR_STMT, NAME_EXPR, NEW_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::unparen;

/// `new InvalidArgumentException('...');` as a statement creates an exception and drops
/// it: nothing is thrown, and the code goes on as if the check had passed. `throw` was
/// meant.
pub(crate) struct UnthrownException(RuleInfo);

impl UnthrownException {
    pub(crate) fn new() -> Self {
        Self(info(
            "unthrown-exception",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an exception is created and dropped without being thrown",
        ))
    }
}

impl Rule for UnthrownException {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(new) = stmt.first_child().map(unparen).filter(|e| e.kind() == NEW_EXPR) else {
                continue;
            };
            let Some(class) = new.first_child().filter(|c| c.kind() == NAME_EXPR) else { continue };
            let name = String::from_utf8_lossy(class.text()).into_owned();
            let short = name.rsplit('\\').next().unwrap_or(&name);
            if !(short.ends_with("Exception") || short.ends_with("Error")) {
                continue;
            }
            cx.report(new, format!("a `{short}` is created but not thrown"))
                .note("add `throw` to raise it")
                .emit();
        }
    }
}
