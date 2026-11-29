use tx0_rule::Context;
use tx0_rust::kind::{ASSIGN_EXPR, FIELD_EXPR, INDEX_EXPR, MACRO_ARGS, PATH_EXPR};

use crate::syntax::one_line_cut;
use crate::syntax::{may_vary, operation, recovered, same_tokens, unparen};

declare! {
    /// `x = x`, `self.len = self.len`: assigning something to itself does nothing, and
    /// usually stands for an assignment from something else, as a constructor argument
    /// with a slightly different name.
    ///
    /// Targets that call functions or methods on the way, as `next().x = next().x`, may
    /// name different places on each side and are left alone, and so are named arguments of
    /// formatting macros, as `name = name` in `format!`, which are not assignments.
    SelfAssignment, "self-assignment", Default, Warning, ["bug"],
    "a place is assigned to itself"
}

impl SelfAssignment {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "=" {
                continue;
            }
            let (target, value) = (unparen(op.left), unparen(op.right));
            if ![PATH_EXPR, FIELD_EXPR, INDEX_EXPR].contains(&target.kind())
                || !same_tokens(target, value)
                || may_vary(target)
                || recovered(expr)
                || expr.parent().is_some_and(|p| p.kind() == MACRO_ARGS)
            {
                continue;
            }
            let text = one_line_cut(cx, target);
            cx.report(expr, format!("`{text}` is assigned to itself"))
                .note("an assignment of a place to itself has no effect")
                .emit();
        }
    }
}
