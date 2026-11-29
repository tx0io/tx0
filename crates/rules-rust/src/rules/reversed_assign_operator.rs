use tx0_rule::Context;
use tx0_rust::kind::{ASSIGN_EXPR, PREFIX_EXPR};

use crate::syntax::one_line_cut;
use crate::syntax::operation;

declare! {
    /// `x =- 1` assigns minus one; it was probably meant as `x -= 1`. The same goes for
    /// `=!` and `=*`. Reported when the operator touches the `=` and is separated from the
    /// target by a space, the way a compound assignment would be written.
    ReversedAssignOperator, "reversed-assign-operator", Default, Warning, ["bug"],
    "`=-`, `=!` or `=*` is written where a compound assignment was likely meant"
}

impl ReversedAssignOperator {
    fn run(cx: &mut Context<'_>) {
        let bytes = cx.text().as_bytes();
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "=" || op.right.kind() != PREFIX_EXPR {
                continue;
            }
            let Some(prefix) = op.right.first_token() else { continue };
            let eq = op.first_operator_token.text_range();
            let after = prefix.text_range();
            let spaced_before = eq.start > 0 && bytes[eq.start as usize - 1].is_ascii_whitespace();
            let spaced_after = bytes.get(after.end as usize).is_some_and(u8::is_ascii_whitespace);
            if eq.end != after.start || !spaced_before || !spaced_after {
                continue;
            }
            let symbol = String::from_utf8_lossy(prefix.text()).into_owned();
            let target = one_line_cut(cx, op.left);
            cx.report(expr, format!("`={symbol}` assigns a {} value to `{target}`", describe(&symbol)))
                .note(format!("`{symbol}=` is the compound assignment"))
                .emit();
        }
    }
}

fn describe(symbol: &str) -> &'static str {
    match symbol {
        "-" => "negated",
        "!" => "inverted",
        _ => "dereferenced",
    }
}
