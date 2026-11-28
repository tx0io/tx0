use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{IF_STMT, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{If, may_vary, one_line, same_tokens, unparen};

/// `if a: ... elif a: ...`: a condition that repeats an earlier one of the same chain is
/// false whenever it is reached, so its branch never runs. Usually one of the two was meant
/// to test something else.
///
/// Between two conditions of a chain only conditions run. The chain is followed only as
/// long as none of them can change what a later one reads: it ends at a condition that
/// calls, awaits, yields or assigns anything. Conditions without names, such as `if 0:`,
/// are constant on purpose and left alone.
pub(crate) struct DuplicateCondition(RuleInfo);

impl DuplicateCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-condition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a condition of an if-elif chain repeats an earlier one",
        ))
    }
}

impl Default for DuplicateCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT).filter_map(If::of) {
            let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
            for &(condition, _) in &stmt.branches {
                let condition = unparen(condition);
                if may_vary(condition) {
                    break;
                }
                if !condition.descendants().any(|n| n.kind() == NAME) {
                    continue;
                }
                match seen.iter().find(|earlier| same_tokens(**earlier, condition)) {
                    Some(&earlier) => {
                        let text = one_line(cx, condition);
                        cx.report(
                            condition,
                            format!("`{text}` is tested earlier in this chain, so this branch never runs"),
                        )
                        .label(earlier, "first tested here")
                        .emit();
                    }
                    None => seen.push(condition),
                }
            }
        }
    }
}
