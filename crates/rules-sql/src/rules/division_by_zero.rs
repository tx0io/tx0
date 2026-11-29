use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{BINARY_EXPR, PERCENT, SLASH};

use super::info;
use crate::syntax::{binary, integer};

/// `x / 0` fails with a division by zero, or gives NULL in MySQL and SQLite; either way the
/// result is not what was meant. A division inside `EXISTS (SELECT 1/0 ...)` is left alone,
/// because that select list is never computed.
pub(crate) struct DivisionByZero(RuleInfo);

impl DivisionByZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "division-by-zero",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a value is divided by the constant zero",
        ))
    }
}

impl Default for DivisionByZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DivisionByZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            if !((b.op.kind() == SLASH || b.op.kind() == PERCENT) && integer(b.right) == Some(0)) {
                continue;
            }
            // `EXISTS (SELECT 1/0 ...)` never computes its select list, and says so on purpose.
            // Asked only of divisions by zero, since it walks up the whole tree.
            if !node.ancestors().any(|a| a.kind() == tx0_sql::kind::EXISTS_EXPR) {
                super::report(cx, node, "division by zero").emit();
            }
        }
    }
}
