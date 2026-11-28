use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, DEFER_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{called, enclosing_function};

/// `defer f.Close()` followed later by `log.Fatal(err)` or `os.Exit(1)`: exiting ends the
/// program on the spot, without running deferred calls, so files are not flushed, locks
/// and temporary files are left behind. Returning an error to the caller, or exiting from
/// `main` after a function that did the work has returned, runs them.
///
/// The exit must be a call of `os.Exit` or of `Fatal`, `Fatalf` or `Fatalln` of `log`,
/// resolved through the imports, in the body of a function after a `defer` statement of
/// the same function, neither of them inside a function literal.
pub(crate) struct ExitSkipsDefer(RuleInfo);

impl ExitSkipsDefer {
    pub(crate) fn new() -> Self {
        Self(info(
            "exit-skips-defer",
            Tier::Recommended,
            Level::Warning,
            &["bug", "resources"],
            "the program exits from a function after a `defer`, so the deferred call never runs",
        ))
    }
}

impl Default for ExitSkipsDefer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExitSkipsDefer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["os", "log"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"os") && !scope::imports(tree, b"log") {
            return;
        }
        let scopes = Scopes::of(cx);
        let defers: Vec<_> = cx.nodes_of(DEFER_STMT).collect();
        if defers.is_empty() {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(exit) = called(&scopes, call).and_then(|(p, f)| match (p, f) {
                (b"os", b"Exit") => Some("os.Exit"),
                (b"log", b"Fatal") => Some("log.Fatal"),
                (b"log", b"Fatalf") => Some("log.Fatalf"),
                (b"log", b"Fatalln") => Some("log.Fatalln"),
                _ => None,
            }) else {
                continue;
            };
            let function = enclosing_function(call);
            let start = call.text_range().start;
            let Some(defer) = defers.iter().find(|d| {
                d.text_range().end <= start && enclosing_function(**d) == function && function.is_some()
            }) else {
                continue;
            };
            cx.report(call, format!("`{exit}` ends the program without running the deferred calls"))
                .label(*defer, "this deferred call does not run")
                .note("return an error instead, and exit where nothing is deferred")
                .emit();
        }
    }
}
