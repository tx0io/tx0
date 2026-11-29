use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};
use tx0_rust::kind::{BIN_EXPR, CALL_EXPR, FIELD_EXPR, METHOD_CALL_EXPR, PAREN_EXPR, PATH_EXPR};

use crate::syntax::one_line_cut;
use crate::syntax::{bool_literal, operation};

declare! {
    /// `done == true` is `done`, and `done == false` is `!done`. The comparison adds nothing
    /// but a chance to get the negation wrong.
    BoolLiteralComparison, "bool-literal-comparison", Recommended, Warning, ["style"],
    "a boolean is compared with `true` or `false`"
}

impl BoolLiteralComparison {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let (value, other) = match (bool_literal(op.left), bool_literal(op.right)) {
                (None, Some(value)) => (value, op.left),
                (Some(value), None) => (value, op.right),
                _ => continue,
            };
            let keep = value == (op.operator == "==");
            let text = cx.text_of(other);
            let atom =
                [PATH_EXPR, FIELD_EXPR, METHOD_CALL_EXPR, CALL_EXPR, PAREN_EXPR].contains(&other.kind());
            let replacement = match (keep, atom) {
                (true, _) => text.to_owned(),
                (false, true) => format!("!{text}"),
                (false, false) => format!("!({text})"),
            };
            let shown = one_line_cut(cx, expr);
            cx.report(expr, format!("`{shown}` compares a boolean with a literal"))
                .fix(
                    Applicability::Safe,
                    format!("replace with `{replacement}`"),
                    vec![replace(expr, replacement.clone())],
                )
                .emit();
        }
    }
}
