use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{ELSE_KW, IF_STMT};

/// A chain of `if` and `else if` without a final `else` leaves open what happens when no
/// test holds: deliberately nothing, or a case that was forgotten. An `else`, even one with
/// a comment, says which.
///
/// Reported is the last `else if` of a chain that has no final `else`.
pub(crate) struct IfChainWithoutElse(RuleInfo);

impl IfChainWithoutElse {
    pub(crate) fn new() -> Self {
        Self(info(
            "if-chain-without-else",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an if-else-if chain ends without an else",
        ))
    }
}

impl Default for IfChainWithoutElse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IfChainWithoutElse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(IF_STMT) {
            let is_else_if =
                stmt.parent().is_some_and(|p| p.kind() == IF_STMT && p.children().nth(2) == Some(stmt));
            if is_else_if
                && stmt.child_token(ELSE_KW).is_none()
                && let Some(keyword) = stmt.first_token()
            {
                found.push(keyword);
            }
        }
        for keyword in found {
            super::facts::report_token(cx, keyword, "this `if`-`else if` chain has no final `else`");
        }
    }
}
