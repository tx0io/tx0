use tx0_rule::Context;
use tx0_rust::kind::{BLOCK, CALL_EXPR, CLOSURE_EXPR, FN};

use crate::syntax::{Call, LOOPS};

declare! {
    /// `Regex::new` compiles the pattern every time it runs, which takes far longer than
    /// matching. In a loop, the pattern is compiled again on every iteration; compiling it
    /// once before the loop, or in a `LazyLock`, does the work once.
    RegexInLoop, "regex-in-loop", Recommended, Warning, ["performance"],
    "a regular expression is compiled inside a loop"
}

impl RegexInLoop {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if !(c.path_ends_with(&["Regex", "new"]) || c.path_ends_with(&["RegexBuilder", "new"])) {
                continue;
            }
            let in_loop = call
                .ancestors()
                .take_while(|a| !matches!(a.kind(), FN | CLOSURE_EXPR))
                .any(|a| a.kind() == BLOCK && a.parent().is_some_and(|p| LOOPS.contains(&p.kind())));
            if in_loop {
                cx.report(call, "this pattern is compiled again on every iteration")
                    .note("compile it once, before the loop")
                    .emit();
            }
        }
    }
}
