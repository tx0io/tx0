use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{CLASSES, FUNCTIONS, int_value};

rule! {
    /// `break` outside a loop or `switch`, or `continue 3` with only two loops around it:
    /// there is nothing to leave, and PHP stops with a compile error. Often a loop was
    /// removed around the statement, or the code moved into a callback.
    JumpOutsideLoop,
    "jump-outside-loop",
    Default,
    Error,
    ["bug"],
    "`break` or `continue` has no loop to leave at that level",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("break") && !cx.text().contains("continue") {
        return;
    }
    let mut found = Vec::new();
    for stmt in cx.nodes_of(BREAK_STMT).chain(cx.nodes_of(CONTINUE_STMT)) {
        let levels = match stmt.first_child() {
            None => 1,
            Some(level) => match int_value(level) {
                Some(n) if n >= 1 => n,
                _ => continue,
            },
        };
        let around = stmt
            .ancestors()
            .take_while(|a| !FUNCTIONS.contains(&a.kind()) && !CLASSES.contains(&a.kind()))
            .filter(|a| matches!(a.kind(), WHILE_STMT | DO_STMT | FOR_STMT | FOREACH_STMT | SWITCH_STMT))
            .count();
        // Code at the top level of an included file can be inside a loop of the includer.
        let top_level = !stmt.ancestors().any(|a| FUNCTIONS.contains(&a.kind()));
        if i64::try_from(around).unwrap_or(i64::MAX) < levels && !top_level {
            found.push((stmt, levels, around));
        }
    }
    for (stmt, levels, around) in found {
        let message = if around == 0 {
            "there is no loop or `switch` to leave".to_owned()
        } else {
            format!("there are only {around} loops to leave, not {levels}")
        };
        cx.report(stmt, message).emit();
    }
}
