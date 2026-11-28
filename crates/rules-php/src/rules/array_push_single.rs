use tx0_diagnostics::Applicability;
use tx0_php::kind::EXPR_STMT;
use tx0_rule::{Context, replace};

use crate::syntax::calls;

rule! {
    /// `array_push($items, $item);` with one value: `$items[] = $item;` does the same
    /// without a function call. The fix rewrites the statement.
    ArrayPushSingle,
    "array-push-single",
    Strict,
    Note,
    ["performance", "style"],
    "`array_push` is called to append one value",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("array_push") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx).filter(|c| c.name() == "array_push" && c.arg_count() == 2 && !c.has_unusual_args())
    {
        if call.node.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
            continue;
        }
        let (Some(array), Some(value)) = (call.arg(0), call.arg(1)) else { continue };
        found.push((call.node, format!("{}[] = {}", cx.text_of(array), cx.text_of(value))));
    }
    for (node, rewrite) in found {
        cx.report(node, "`array_push` appends a single value")
            .fix(Applicability::Safe, "append with `[]`", vec![replace(node, rewrite)])
            .emit();
    }
}
