use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, FUNC_DECL, IDENT, PARAM_DECL, PARAM_LIST, RECEIVER};
use tx0_rule::{Context, Rule};

use super::info;

/// `func TestMain(m *testing.M) { setup() }`: when a package has a `TestMain`, `go test`
/// calls it instead of running the tests, and only `m.Run()` runs them. Without that call
/// every test of the package is skipped, and the package passes.
///
/// Reported is a function `TestMain` with one parameter in a test file whose body never
/// calls `Run` on that parameter nor passes it to a function, which may call it.
pub(crate) struct TestmainSkipsRun(RuleInfo);

impl TestmainSkipsRun {
    pub(crate) fn new() -> Self {
        Self(info(
            "testmain-skips-run",
            Tier::Default,
            Level::Warning,
            &["bug", "test"],
            "a `TestMain` that never calls `m.Run`, so none of the package's tests run",
        ))
    }
}

impl Default for TestmainSkipsRun {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestmainSkipsRun {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.path().ends_with("_test.go") || !cx.text().contains("TestMain") {
            return;
        }
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(name) = function.child_token(IDENT) else { continue };
            if name.text() != b"TestMain" || function.child(RECEIVER).is_some() {
                continue;
            }
            let params: Vec<_> = function
                .child(PARAM_LIST)
                .map(|l| l.children().filter(|p| p.kind() == PARAM_DECL).collect())
                .unwrap_or_default();
            let [param] = params[..] else { continue };
            let Some(m) = param.child_token(IDENT) else { continue };
            let Some(body) = function.child(BLOCK) else { continue };
            // `m.Run()`, or `m.Run` handed to a helper as a function value.
            let runs = body.descendants().any(|n| {
                n.kind() == tx0_go::kind::SELECTOR_EXPR
                    && n.first_child().is_some_and(|r| r.text() == m.text())
                    && n.child_token(IDENT).is_some_and(|f| f.text() == b"Run")
            });
            // A helper that is given `m` may run the tests.
            let handed = body
                .descendants()
                .any(|n| n.kind() == tx0_go::kind::ARG_LIST && n.children().any(|a| a.text() == m.text()));
            if !runs && !handed {
                cx.report(param, "`TestMain` does not call `Run`, so the tests are never run")
                    .note("call `m.Run()` and exit with its result")
                    .emit();
            }
        }
    }
}
