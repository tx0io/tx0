use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};
use tx0_rust::kind::{
    BIN_EXPR, CALL_EXPR, CLOSURE_EXPR, FIELD_EXPR, FN, IDENT_PAT, LET_STMT, MACRO_CALL, METHOD_CALL_EXPR,
    PARAM, PAREN_EXPR, PATH_EXPR, PATH_TYPE, PREFIX_EXPR,
};
use tx0_syntax::SyntaxNode;

use crate::syntax::one_line_cut;
use crate::syntax::{MethodCall, bool_literal, macro_name, operation, unparen};

declare! {
    /// `done == true` is `done`, and `done == false` is `!done`. The comparison adds nothing
    /// but a chance to get the negation wrong.
    ///
    /// Without types the rule cannot tell a `bool` from a type that also compares with one,
    /// such as `serde_json::Value`, where `v == true` is the right test and the shorter form
    /// does not compile. So the operand must be a `bool` by its form, or a name of the same
    /// function that is certainly one. By its form: a comparison, `&&` or `||`, `!` before
    /// such an operand, a call of a method named `is_...` or `has_...` or of `contains`,
    /// `starts_with` or `ends_with`, or `matches!`. A name: a parameter declared `bool`, or
    /// a variable declared `bool` or initialized with `true`, `false` or a `bool` by its form,
    /// in every declaration of that name in the function. The fix is then safe.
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
            if !is_bool(other) && !bool_name(other) {
                continue;
            }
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

/// Whether an expression is a `bool` by its form, whatever the types around it.
fn is_bool(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == BIN_EXPR => operation(expr)
            .is_some_and(|op| ["==", "!=", "<", "<=", ">", ">=", "&&", "||"].contains(&op.operator)),
        // `!` is also the bitwise not of integers.
        k if k == PREFIX_EXPR => {
            expr.first_token().is_some_and(|t| t.text() == b"!") && expr.first_child().is_some_and(is_bool)
        }
        k if k == METHOD_CALL_EXPR => MethodCall::of(expr).is_some_and(|call| {
            let name = call.name.text();
            name.starts_with(b"is_")
                || name.starts_with(b"has_")
                || [&b"contains"[..], b"starts_with", b"ends_with"].contains(&name)
        }),
        k if k == MACRO_CALL => macro_name(expr) == Some("matches"),
        _ => false,
    }
}

/// Whether an expression is a plain name that every declaration of it in the enclosing
/// function declares or initializes as a `bool`.
fn bool_name(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() != PATH_EXPR || expr.text().iter().any(|b| !(b.is_ascii_alphanumeric() || *b == b'_')) {
        return false;
    }
    let name = expr.text();
    let Some(function) = expr.ancestors().find(|a| a.kind() == FN || a.kind() == CLOSURE_EXPR) else {
        return false;
    };
    let mut declared = false;
    for node in function.descendants().filter(|n| n.kind() == PARAM || n.kind() == LET_STMT) {
        let Some(pattern) = node.children().find(|c| c.kind() == IDENT_PAT) else { continue };
        if pattern.text() != name && pattern.text().rsplit(|b| *b == b' ').next() != Some(name) {
            continue;
        }
        let typed = node.children().find(|c| c.kind() == PATH_TYPE).map(|t| t.text() == b"bool");
        let boolean = match typed {
            Some(typed) => typed,
            None => {
                node.kind() == LET_STMT
                    && node.children().last().filter(|v| *v != pattern).is_some_and(|v| {
                        let v = unparen(v);
                        is_bool(v) || bool_literal(v).is_some()
                    })
            }
        };
        if !boolean {
            return false;
        }
        declared = true;
    }
    declared
}
