use tx0_php::kind::{CASE_CLAUSE, SWITCH_BODY, SWITCH_STMT};
use tx0_rule::Context;

rule! {
    /// A `switch` with fewer than three labels, `default` included: an `if` says the same
    /// with less ceremony and without the risk of a missing `break`.
    SwitchTooFewCases,
    "switch-too-few-cases",
    Strict,
    Note,
    ["style"],
    "a `switch` has fewer than three labels",
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(SWITCH_STMT)
        .filter(|s| {
            s.child(SWITCH_BODY).is_some_and(|b| b.children().filter(|c| c.kind() == CASE_CLAUSE).count() < 3)
        })
        .collect();
    for stmt in found {
        cx.report_span(
            crate::syntax::keyword_span(stmt),
            crate::symbol(stmt),
            "this `switch` has fewer than three labels",
        )
        .note("use `if`")
        .emit();
    }
}
