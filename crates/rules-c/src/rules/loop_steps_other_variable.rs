use tx0_c::kind::{FOR_STMT, NAME_REF, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::parts::{for_parts, relational, stepped, text};
use super::{as_written, info};
use crate::facts::{address_taken, changes, function_of, mentions};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::{may_vary, operation, unparen};

/// `for (j = 0; j < m; i++)`: the condition tests one variable and the step changes
/// another, and nothing in the loop changes the one tested, so the loop runs forever or
/// not at all. In nested loops this is usually the outer counter typed by mistake.
///
/// The condition must compare a local variable or parameter with `<`, `<=`, `>`, `>=` or
/// `!=`, the step increment or decrement another one, and neither the step nor the body
/// may change the tested variable or anything its bound reads, nor may the function take
/// its address.
pub(crate) struct LoopStepsOtherVariable(RuleInfo);

impl LoopStepsOtherVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-steps-other-variable",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-835"],
            "a `for` loop tests one variable and steps another, so its condition never changes",
        ))
    }
}

impl Default for LoopStepsOtherVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopStepsOtherVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(parts) = for_parts(stmt) else { continue };
            let (Some(condition), Some(step), Some(body)) = (parts.condition, parts.step, parts.body) else {
                continue;
            };
            let Some(op) = operation(unparen(condition)) else { continue };
            if !(relational(op.op()) || op.op() == NEQ) {
                continue;
            }
            let Some(tested) = scopes.decl_of(op.left) else { continue };
            if !matches!(tested.kind, DeclKind::Local | DeclKind::Parameter) || !tested.certain() {
                continue;
            }
            let Some((stepped, _)) = stepped(&scopes, step) else { continue };
            if stepped == tested || mentions(&scopes, step, tested) || mentions(&scopes, op.right, stepped) {
                continue;
            }
            if may_vary(op.right)
                || changes(&scopes, body, tested)
                || super::parts::macro_may_change(&scopes, body, tested)
            {
                continue;
            }
            let bound_changes =
                op.right.descendants().chain(std::iter::once(op.right)).filter(|n| n.kind() == NAME_REF).any(
                    |n| {
                        scopes.decl_of(n).is_some_and(|d| {
                            changes(&scopes, body, d)
                                || (!matches!(d.kind, DeclKind::Local | DeclKind::Parameter)
                                    && has_call(body))
                        })
                    },
                );
            let Some(function) = function_of(stmt) else { continue };
            if bound_changes || address_taken(&scopes, function, tested) || !as_written(&scopes, stmt) {
                continue;
            }
            cx.report(
                step,
                format!(
                    "the loop tests `{}` but its step changes `{}`",
                    text(tested.name),
                    text(stepped.name)
                ),
            )
            .label(condition, "the condition")
            .note("nothing in the loop changes the variable the condition tests")
            .emit();
        }
    }
}

fn has_call(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    node.descendants().any(|n| n.kind() == tx0_c::kind::CALL_EXPR)
}
