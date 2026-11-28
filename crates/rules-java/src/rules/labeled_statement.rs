use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::LABELED_STMT;

/// A labeled `break` or `continue` jumps across several levels of loops at once, which
/// makes the flow hard to follow. Moving the inner loop into a method that returns usually
/// says the same more plainly.
///
/// Reported is every labeled statement.
pub(crate) struct LabeledStatement(RuleInfo);

impl LabeledStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "labeled-statement",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a statement carries a label for a break or continue that jumps out of nested loops",
        ))
    }
}

impl Default for LabeledStatement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LabeledStatement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LABELED_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(LABELED_STMT) {
            found.push((stmt.child(tx0_java::kind::NAME).unwrap_or(stmt), "a label for jumps across loops"));
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
