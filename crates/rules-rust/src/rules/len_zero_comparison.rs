use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};
use tx0_rust::kind::{BIN_EXPR, FN};
use tx0_syntax::SyntaxNode;

use crate::syntax::{MethodCall, int_value, item_name, operation, unparen};

declare! {
    /// `v.len() == 0` asks whether `v` is empty, which `v.is_empty()` says directly; every
    /// collection and string in the standard library has it, and some types can answer it
    /// faster than they can count.
    LenZeroComparison, "len-zero-comparison", Strict, Warning, ["style"],
    "a length is compared with zero or one instead of calling `is_empty`"
}

fn length_receiver(expr: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let call = MethodCall::of(unparen(expr))?;
    (call.named("len") && call.arg_count() == 0).then_some(call.receiver)
}

impl LenZeroComparison {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            // inside `is_empty` the suggested form would call the function itself
            if expr
                .ancestors()
                .find(|a| a.kind() == FN)
                .is_some_and(|f| matches!(item_name(f), Some("is_empty" | "len")))
            {
                continue;
            }
            let (receiver, operator, value) = if let Some(r) = length_receiver(op.left) {
                (r, op.operator, int_value(op.right))
            } else if let Some(r) = length_receiver(op.right) {
                let flipped = match op.operator {
                    "<" => ">",
                    ">" => "<",
                    "<=" => ">=",
                    ">=" => "<=",
                    other => other,
                };
                (r, flipped, int_value(op.left))
            } else {
                continue;
            };
            let empty = match (operator, value) {
                ("==" | "<=", Some(0)) | ("<", Some(1)) => true,
                ("!=" | ">", Some(0)) | (">=", Some(1)) => false,
                _ => continue,
            };
            let text = cx.text_of(receiver);
            let replacement =
                if empty { format!("{text}.is_empty()") } else { format!("!{text}.is_empty()") };
            cx.report(expr, format!("`{replacement}` says this directly"))
                .fix(
                    Applicability::Unsafe,
                    format!("replace with `{replacement}`"),
                    vec![replace(expr, replacement.clone())],
                )
                .emit();
        }
    }
}
