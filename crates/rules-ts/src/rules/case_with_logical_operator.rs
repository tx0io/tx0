use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::CASE_CLAUSE;

use super::info;
use crate::syntax::{operation, recovered, unparen};

/// `case "a" || "b":`: a `case` compares the `switch` value with the result of its
/// expression, and `"a" || "b"` is just `"a"`, so the `"b"` case is never matched. Two
/// `case` labels in a row, `case "a": case "b":`, match both.
///
/// Reported are `case` expressions that are `||`, `&&` or `,` of constants. Expressions
/// with names, `this`, member accesses or calls, as `case isAdmin && role:` in a
/// `switch (true)`, are left alone.
pub(crate) struct CaseWithLogicalOperator(RuleInfo);

impl CaseWithLogicalOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "case-with-logical-operator",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `case` label combines values with `||`, `&&` or `,`, so it matches only one of them",
        ))
    }
}

impl Default for CaseWithLogicalOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaseWithLogicalOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CASE_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CASE_CLAUSE) {
            let Some(test) = clause.first_child().map(unparen) else { continue };
            let combined = test.kind() == tx0_ts::kind::SEQUENCE_EXPR
                || operation(test).is_some_and(|o| matches!(o.operator, "||" | "&&"));
            let constants = test.descendants().all(|n| !matches!(n.kind(), k if k == tx0_ts::kind::NAME_REF || k == tx0_ts::kind::THIS_EXPR || k == tx0_ts::kind::MEMBER_EXPR || k == tx0_ts::kind::CALL_EXPR));
            if !combined || !constants || recovered(clause) {
                continue;
            }
            cx.report(test, "this `case` matches only one value; list each value in a `case` of its own")
                .emit();
        }
    }
}
