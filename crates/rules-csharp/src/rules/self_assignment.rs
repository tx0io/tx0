use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ANONYMOUS_OBJECT_CREATION, ASSIGN_EXPR, INITIALIZER_EXPR, MEMBER_ACCESS, NAME_REF, THIS_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{one_line, operation, recovered, same_tokens, unparen};

/// `x = x` and `this.count = count` written as `count = count` change nothing; usually the
/// other side was meant to be a parameter or a different member, and the field keeps its old
/// value. Compound assignments and expressions with calls or increments are left alone.
pub(crate) struct SelfAssignment(RuleInfo);

impl SelfAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a variable, field or property is assigned to itself",
        ))
    }
}

impl Default for SelfAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.operator != "="
                || !field_or_variable(op.left)
                || !same_tokens(unparen(op.left), unparen(op.right))
            {
                continue;
            }
            if recovered(assign)
                || assign
                    .parent()
                    .is_some_and(|p| p.kind() == INITIALIZER_EXPR || p.kind() == ANONYMOUS_OBJECT_CREATION)
            {
                continue;
            }
            let shown = one_line(cx, op.left);
            cx.report(assign, format!("`{shown}` is assigned to itself"))
                .note("the right side was probably meant to be another variable")
                .emit();
        }
    }
}

/// Whether an expression is a simple name or `this.name`. Assigning a member of another
/// object to itself can be meant to run its setter, so those are left alone.
fn field_or_variable(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == NAME_REF && expr.children().next().is_none()
        || expr.kind() == MEMBER_ACCESS && expr.first_child().is_some_and(|r| r.kind() == THIS_EXPR)
}
