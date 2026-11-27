use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};
use tx0_rust::kind::{
    BLOCK, CALL_EXPR, FIELD_EXPR, IF_EXPR, LET_EXPR, METHOD_CALL_EXPR, PAREN_EXPR, PATH_EXPR,
};

use crate::syntax::{bool_literal, sole_expression};

declare! {
    /// `if c { true } else { false }` is `c`, and the reverse is `!c`. The `if` spells out
    /// what the condition already is.
    NeedlessBoolIf, "needless-bool-if", Recommended, Warning, ["style"],
    "an `if` returns `true` in one branch and `false` in the other"
}

impl NeedlessBoolIf {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(IF_EXPR) {
            let mut children = expr.children();
            let (Some(condition), Some(then), Some(otherwise)) =
                (children.next(), children.next(), children.next())
            else {
                continue;
            };
            if then.kind() != BLOCK || otherwise.kind() != BLOCK {
                continue;
            }
            if condition.kind() == LET_EXPR || condition.descendants().any(|d| d.kind() == LET_EXPR) {
                continue;
            }
            let then_value = sole_expression(then).and_then(bool_literal);
            let else_value = sole_expression(otherwise).and_then(bool_literal);
            let (Some(a), Some(b)) = (then_value, else_value) else { continue };
            if a == b {
                continue;
            }
            let text = cx.text_of(condition);
            let atom =
                [PATH_EXPR, FIELD_EXPR, METHOD_CALL_EXPR, CALL_EXPR, PAREN_EXPR].contains(&condition.kind());
            let replacement = match (a, atom) {
                (true, _) => text.to_owned(),
                (false, true) => format!("!{text}"),
                (false, false) => format!("!({text})"),
            };
            let edit = replace(expr, replacement.clone());
            let Some(keyword) = expr.first_token() else { continue };
            crate::syntax::report_at(cx, keyword, "this `if` gives the value of its condition")
                .fix(Applicability::Safe, format!("replace with `{replacement}`"), vec![edit])
                .emit();
        }
    }
}
