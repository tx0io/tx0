use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{EXPR_STMT, NAMED_EXPR};
use tx0_rule::{Context, Rule};

use crate::syntax::unparen;

use super::info;

/// `(x := value)` on its own line binds `x` exactly like `x = value`, but makes readers look for
/// the expression that uses the value. The walrus operator is for conditions and
/// comprehensions.
pub(crate) struct StandaloneAssignmentExpression(RuleInfo);

impl StandaloneAssignmentExpression {
    pub(crate) fn new() -> Self {
        Self(info(
            "standalone-assignment-expression",
            Tier::Strict,
            Level::Note,
            &["style"],
            "an assignment expression `:=` stands as a statement of its own, where a plain `=` says the same",
        ))
    }
}

impl Default for StandaloneAssignmentExpression {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StandaloneAssignmentExpression {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(":=") {
            return;
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            if stmt.first_child().map(unparen).is_some_and(|e| e.kind() == NAMED_EXPR) {
                cx.report(stmt, "a statement-level `:=` is an ordinary assignment").emit();
            }
        }
    }
}
