use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `x == None` requires the contained type to implement `PartialEq` and reads less directly
    /// than `x.is_none()`.
    CompareWithNone, "compared-with-none", Strict, Warning, ["style"],
    "an `Option` is compared with `None` using `==` or `!=`, where `is_none()` and `is_some()` say it without needing `PartialEq`"
}

impl CompareWithNone {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let none = |e| simple_name(e) == Some("None");
            if none(op.left) || none(op.right) {
                let better = if op.operator == "==" { "is_none()" } else { "is_some()" };
                cx.report(expr, format!("`{better}` checks this directly")).emit();
            }
        }
    }
}
