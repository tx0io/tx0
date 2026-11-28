use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, FUNC_DECL, IDENT, RECEIVER};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;
use crate::version::{GO_MOD, before};

/// `for range time.Tick(time.Second)` in a function that returns: before Go 1.23 the
/// ticker behind `time.Tick` is never stopped and never collected, so every call leaks a
/// ticker that keeps firing. `time.NewTicker` with a deferred `Stop` releases it. Since
/// Go 1.23 unreferenced tickers are collected.
///
/// The rule applies to files whose nearest `go.mod` names a version before 1.23. Reported
/// are calls of `time.Tick`, resolved through the imports, inside functions other than
/// `main` and `init`, which run once for the life of the program.
pub(crate) struct TickLeak(RuleInfo);

impl TickLeak {
    pub(crate) fn new() -> Self {
        Self(info(
            "tick-leak",
            Tier::Recommended,
            Level::Warning,
            &["bug", "resources"],
            "`time.Tick` is called in a function that returns, which leaks its ticker before Go 1.23",
        ))
    }
}

impl Default for TickLeak {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TickLeak {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["time"])
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(GO_MOD)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"time") || !before(cx, 23) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"time", b"Tick")) {
                continue;
            }
            let Some(function) = call.ancestors().find(|a| a.kind() == FUNC_DECL) else { continue };
            let once = function.kind() == FUNC_DECL
                && function.child(RECEIVER).is_none()
                && function.child_token(IDENT).is_some_and(|n| n.text() == b"main" || n.text() == b"init");
            if once {
                continue;
            }
            cx.report(call, "the ticker of `time.Tick` is never stopped, so each call leaks one")
                .note("use `time.NewTicker` and defer its `Stop`")
                .emit();
        }
    }
}
