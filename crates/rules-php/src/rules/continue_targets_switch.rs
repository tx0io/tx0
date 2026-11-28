use tx0_php::kind::*;
use tx0_rule::Context;

rule! {
    /// `continue;` directly in a `switch`: PHP counts `switch` as a loop for `continue`,
    /// so the statement leaves the switch like `break` and the loop around it goes on
    /// after the switch, not with its next iteration. PHP 7.3 warns about it. `continue 2`
    /// continues the loop; `break` says what happens now.
    ContinueTargetsSwitch,
    "continue-targets-switch",
    Default,
    Error,
    ["bug"],
    "`continue` in a `switch` acts as `break`",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for stmt in cx.nodes_of(CONTINUE_STMT) {
        if stmt.children().next().is_some() {
            continue;
        }
        let target = stmt.ancestors().find(|a| {
            matches!(a.kind(), SWITCH_STMT | WHILE_STMT | DO_STMT | FOR_STMT | FOREACH_STMT)
                || crate::syntax::FUNCTIONS.contains(&a.kind())
        });
        if target.is_some_and(|t| t.kind() == SWITCH_STMT) {
            found.push(stmt);
        }
    }
    for stmt in found {
        cx.report(stmt, "this `continue` leaves the switch like `break`")
            .note("write `continue 2` to go on with the loop, or `break`")
            .emit();
    }
}
