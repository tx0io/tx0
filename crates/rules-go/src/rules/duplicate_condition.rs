use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::IF_STMT;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{If, may_vary_besides_len, one_line, same_tokens, unparen};

/// `if a {} else if a {}`: a condition that repeats an earlier one of the same chain is
/// false whenever it is reached, so its branch never runs. Usually one of the two was meant
/// to test something else.
///
/// Between two conditions of a chain only conditions and init statements run. The chain is
/// followed only as long as neither can change what a later condition reads: it ends at an
/// `else if` with an init statement and at a condition that receives or calls anything
/// but `len` and `cap`.
pub(crate) struct DuplicateCondition(RuleInfo);

impl DuplicateCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-condition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a condition of an if-else chain repeats an earlier one",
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

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let heads = tree
            .root()
            .descendants()
            .filter(|n| n.kind() == IF_STMT && n.parent().is_none_or(|p| p.kind() != IF_STMT));
        for head in heads {
            let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
            let mut link = If::of(head);
            while let Some(stmt) = link {
                let condition = unparen(stmt.condition);
                if (stmt.init.is_some() && !seen.is_empty()) || may_vary_besides_len(condition) {
                    break;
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
                link = stmt.otherwise.filter(|n| n.kind() == IF_STMT).and_then(If::of);
            }
        }
    }
}
