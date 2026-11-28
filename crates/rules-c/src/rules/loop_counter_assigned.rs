use tx0_c::kind::FOR_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::facts::{changes, name_of};
use crate::scope::Scopes;
use crate::syntax::operation;

/// `for (i = 0; i < n; i++) { ... i += 2; ... }`: a counter that the body changes as well
/// as the head makes the number of steps hard to see; a `while` loop says it openly.
pub(crate) struct LoopCounterAssigned(RuleInfo);

impl LoopCounterAssigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-counter-assigned",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the counter of a `for` loop is also changed in the body of the loop",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(FOR_STMT) {
            let parts: Vec<_> = stmt.children().collect();
            if parts.len() < 3 {
                continue;
            }
            let body = parts[parts.len() - 1];
            let step = parts[parts.len() - 2];
            let Some(condition) = parts.get(parts.len() - 3) else { continue };
            let Some(op) = operation(crate::syntax::unparen(*condition)) else { continue };
            let Some(decl) = scopes.decl_of(op.left) else { continue };
            if !changes(&scopes, step, decl) || !changes(&scopes, body, decl) || !as_written(&scopes, stmt) {
                continue;
            }
            let Some(place) = body.descendants().find(|n| changes_here(&scopes, *n, decl)) else { continue };
            let name = name_of(decl.name);
            cx.report(place, format!("the loop counter `{name}` is changed in the body as well")).emit();
        }
    }
}

/// Whether a node itself assigns, increments or decrements the variable.
fn changes_here(scopes: &Scopes<'_>, node: tx0_syntax::SyntaxNode<'_>, decl: crate::scope::Decl<'_>) -> bool {
    let target = match node.kind() {
        k if k == tx0_c::kind::ASSIGN_EXPR => node.first_child(),
        k if k == tx0_c::kind::POSTFIX_EXPR || k == tx0_c::kind::PREFIX_EXPR => node
            .child_tokens()
            .any(|t| t.kind() == tx0_c::kind::PLUS2 || t.kind() == tx0_c::kind::MINUS2)
            .then(|| node.first_child())
            .flatten(),
        _ => None,
    };
    target.is_some_and(|t| scopes.decl_of(t) == Some(decl))
}
