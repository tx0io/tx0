use tx0_diagnostics::Applicability;
use tx0_php::kind::*;
use tx0_rule::{Context, replace};

use crate::syntax::calls;

rule! {
    /// `is_null($x)`: the comparison `$x === null` says the same without a function call.
    /// The fix rewrites the call where no operator around it could bind differently.
    IsNullCall,
    "is-null-call",
    Strict,
    Note,
    ["style"],
    "`is_null($x)` is called instead of comparing with `null`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("is_null") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx).filter(|c| c.name() == "is_null" && c.arg_count() == 1) {
        let Some(arg) = call.arg(0) else { continue };
        let free = call.node.parent().is_some_and(|p| {
            matches!(p.kind(), IF_STMT | ELSEIF_CLAUSE | WHILE_STMT | RETURN_STMT | ARG_LIST | ARRAY_ELEMENT)
                || p.kind() == ASSIGN_EXPR && p.first_child() != Some(call.node)
        });
        let simple = matches!(arg.kind(), VARIABLE | PROPERTY_FETCH | INDEX_EXPR | STATIC_PROPERTY);
        found.push((call.node, (free && simple).then(|| format!("{} === null", cx.text_of(arg).trim()))));
    }
    for (node, rewrite) in found {
        let report = cx.report(node, "`is_null` can be written as `=== null`");
        match rewrite {
            Some(rewrite) => {
                report.fix(Applicability::Safe, "compare with `null`", vec![replace(node, rewrite)]).emit();
            }
            None => report.emit(),
        }
    }
}
