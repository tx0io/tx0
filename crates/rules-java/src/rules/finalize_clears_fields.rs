use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{ASSIGN_EXPR, LITERAL, METHOD_DECL, NULL_KW};

use crate::decl;
use crate::scope::{Scopes, VarKind};
use crate::syntax::{operation, unparen};

/// When `finalize` runs, the object is already unreachable, and so is everything only it
/// refers to. Setting its fields to `null` there frees nothing sooner and only makes the
/// finalizer slower.
///
/// Reported is an assignment of `null` to a field inside `finalize()`.
pub(crate) struct FinalizeClearsFields(RuleInfo);

impl FinalizeClearsFields {
    pub(crate) fn new() -> Self {
        Self(info(
            "pointless-finalizer-cleanup",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "finalize() sets fields to null, which does not help the garbage collector",
        ))
    }
}

impl Default for FinalizeClearsFields {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinalizeClearsFields {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if !decl::is_method(method, "finalize", 0) {
                continue;
            }
            for expr in method.descendants().filter(|n| n.kind() == ASSIGN_EXPR) {
                let Some(op) = operation(expr).filter(|o| o.operator == "=") else { continue };
                let null = unparen(op.right).kind() == LITERAL
                    && unparen(op.right).first_token().is_some_and(|t| t.kind() == NULL_KW);
                if null && scopes.variable_of(op.left).is_some_and(|v| v.kind == VarKind::Field) {
                    found.push((expr, "clearing fields in `finalize` frees nothing sooner"));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
