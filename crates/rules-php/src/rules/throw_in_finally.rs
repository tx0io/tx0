use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::FUNCTIONS;

rule! {
    /// `finally { throw new CleanupFailed(); }`: an exception thrown in `finally` replaces
    /// the one that was already on its way out of the `try`, which is lost unless passed
    /// on as `previous`. Clean up without throwing, or catch inside the `finally`.
    ThrowInFinally,
    "throw-in-finally",
    Recommended,
    Warning,
    ["bug"],
    "an exception is thrown in a `finally` block",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("finally") {
        return;
    }
    let mut found = Vec::new();
    for clause in cx.nodes_of(FINALLY_CLAUSE) {
        for throw in clause.descendants().filter(|d| d.kind() == THROW_EXPR) {
            let inside = throw
                .ancestors()
                .take_while(|a| *a != clause)
                .any(|a| FUNCTIONS.contains(&a.kind()) || a.kind() == TRY_STMT);
            if !inside {
                found.push(throw);
            }
        }
    }
    for throw in found {
        cx.report(throw, "an exception thrown here replaces the one leaving the `try`").emit();
    }
}
