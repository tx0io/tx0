use tx0_diagnostics::Applicability;
use tx0_php::kind::*;
use tx0_rule::{Context, replace};

rule! {
    /// `return;` as the last statement of a function: the function returns there anyway,
    /// so the statement only adds a line. The fix removes it.
    UselessReturn,
    "useless-return",
    Strict,
    Note,
    ["style"],
    "a function ends with an empty `return`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("return;") {
        return;
    }
    let mut found = Vec::new();
    for kind in [FUNCTION_DECL, METHOD_DECL, CLOSURE] {
        for function in cx.nodes_of(kind) {
            let Some(last) = function.child(BLOCK).and_then(|b| b.children().last()) else { continue };
            if last.kind() == RETURN_STMT && last.first_child().is_none() && !crate::syntax::has_comment(last)
            {
                found.push(last);
            }
        }
    }
    for stmt in found {
        cx.report(stmt, "this `return` is the end of the function anyway")
            .fix(Applicability::Safe, "remove it", vec![replace(stmt, "")])
            .emit();
    }
}
