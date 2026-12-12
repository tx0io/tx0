use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ELSE_CLAUSE, ELSEIF_CLAUSE, IF_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{condition, may_vary, recovered, same_tokens_any_case, snippet};

/// `if ($a) ... elseif ($a) ...`: a condition repeated further down a chain of `if`,
/// `elseif` and `else if` can never be true there, since the first one already took the
/// case. Conditions that call something are left alone, since a call can give a
/// different answer the second time.
pub(crate) struct DuplicateCondition(RuleInfo);

impl DuplicateCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-condition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a condition in an if-elseif chain repeats an earlier one",
        ))
    }
}

/// The conditions of a chain that starts at `stmt`, through `elseif` and `else if`.
fn chain(stmt: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let mut out = Vec::new();
    let mut current = Some(stmt);
    while let Some(stmt) = current.take() {
        out.extend(condition(stmt));
        for child in stmt.children() {
            match child.kind() {
                ELSEIF_CLAUSE => out.extend(condition(child)),
                ELSE_CLAUSE => current = child.first_child().filter(|c| c.kind() == IF_STMT),
                _ => {}
            }
        }
    }
    out
}

impl Rule for DuplicateCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            // Only from the head of a chain, not from an `if` that is its `else`.
            if stmt.parent().is_some_and(|p| p.kind() == ELSE_CLAUSE) {
                continue;
            }
            let conditions = chain(stmt);
            // Earlier conditions by a hash of their tokens, so that a long chain is not
            // compared condition by condition.
            let mut earlier_by_hash: std::collections::HashMap<u64, Vec<SyntaxNode<'_>>> =
                std::collections::HashMap::new();
            for later in &conditions {
                let hash = crate::syntax::tokens_hash_any_case(*later);
                let skip = may_vary(*later) || recovered(*later);
                let earlier = if skip {
                    None
                } else {
                    earlier_by_hash
                        .get(&hash)
                        .and_then(|c| c.iter().find(|c| same_tokens_any_case(**c, *later)))
                }
                .copied();
                earlier_by_hash.entry(hash).or_default().push(*later);
                if let Some(earlier) = earlier {
                    let text = snippet(*later);
                    cx.report(*later, format!("the condition `{text}` was already checked above"))
                        .label(earlier, "first checked here")
                        .note("this branch can never run")
                        .emit();
                }
            }
        }
    }
}
