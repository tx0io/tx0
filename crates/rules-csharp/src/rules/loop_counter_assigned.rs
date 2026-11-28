use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ASSIGN_EXPR, FOR_STMT, LOCAL_DECL, MINUS2, NAME, NAME_REF, PLUS2, POSTFIX_EXPR, PREFIX_EXPR,
    VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{enclosing_body, text, unparen};

/// A `for` loop says in its header how its counter moves; changing the counter in the body
/// as well makes the number of rounds hard to see and easy to break. A `while` loop says
/// that the steps vary.
pub(crate) struct LoopCounterAssigned(RuleInfo);

impl LoopCounterAssigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-counter-assigned",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "the counter of a `for` loop is also changed inside its body",
        ))
    }
}

impl Default for LoopCounterAssigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopCounterAssigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(decl) = stmt.child(LOCAL_DECL) else { continue };
            let names: Vec<Vec<u8>> = decl
                .children()
                .filter(|d| d.kind() == VAR_DECLARATOR)
                .filter_map(|d| d.child(NAME))
                .map(|n| n.text().to_vec())
                .collect();
            let Some(body) = stmt.children().last() else { continue };
            for node in body.descendants() {
                if enclosing_body(node).is_some_and(|b| stmt.text_range().start < b.text_range().start) {
                    continue;
                }
                let target = match node.kind() {
                    k if k == ASSIGN_EXPR => node.first_child(),
                    k if (k == PREFIX_EXPR || k == POSTFIX_EXPR)
                        && node.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2) =>
                    {
                        node.first_child()
                    }
                    _ => None,
                };
                let Some(target) = target.map(unparen).filter(|t| t.kind() == NAME_REF) else { continue };
                if names.iter().any(|n| n.as_slice() == target.text()) {
                    let shown = text(target);
                    cx.report(node, format!("the loop counter `{shown}` is also changed in the body")).emit();
                }
            }
        }
    }
}
