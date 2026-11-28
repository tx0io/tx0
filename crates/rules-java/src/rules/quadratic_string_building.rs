use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::ASSIGN_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::{LOOPS, enclosing, operation, same_tokens, unparen};
use crate::types::{STRING, variable_type};

/// `report += line;` in a loop copies the whole string built so far on every pass, since
/// strings cannot change: building a text of n pieces this way takes time proportional to
/// n squared. A `StringBuilder` appends in place, and `String.join` or a `Collectors.joining`
/// does the same for a list.
///
/// Reported are `+=` and `s = s + ...` on a local `String` variable declared outside the
/// innermost loop around the assignment.
pub(crate) struct QuadraticStringBuilding(RuleInfo);

impl QuadraticStringBuilding {
    pub(crate) fn new() -> Self {
        Self(info(
            "quadratic-string-building",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a string is extended with `+` on every pass of a loop, copying it each time",
        ))
    }
}

impl Default for QuadraticStringBuilding {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for QuadraticStringBuilding {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let appends = op.operator == "+="
                || (op.operator == "="
                    && operation(unparen(op.right)).is_some_and(|r| {
                        r.operator == "+" && same_tokens(unparen(r.left), unparen(op.left))
                    }));
            if !appends {
                continue;
            }
            let Some(var) = scopes.variable_of(op.left).filter(|v| v.kind == VarKind::Local) else {
                continue;
            };
            if variable_type(&scopes, var) != Some(STRING) {
                continue;
            }
            let Some(lp) = enclosing(expr).find(|a| LOOPS.contains(&a.kind())) else { continue };
            if var.node.ancestors().any(|a| a == lp) {
                continue;
            }
            let name = String::from_utf8_lossy(var.name.text()).into_owned();
            cx.report(expr, format!("`{name}` is copied on every pass of the loop"))
                .label(lp, "the loop")
                .note("append to a `StringBuilder` instead")
                .emit();
        }
    }
}
