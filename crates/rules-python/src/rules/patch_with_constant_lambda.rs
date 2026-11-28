use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{LAMBDA_EXPR, NAME};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};
use crate::syntax::unparen;

use super::info;

/// `patch("mod.f", lambda *a, **k: 3)` makes a stand-in that cannot be inspected: calls are not
/// recorded and the arguments are not checked. `patch("mod.f", return_value=3)` gives a mock
/// that returns the same value and records how it was called.
pub(crate) struct PatchWithConstantLambda(RuleInfo);

impl PatchWithConstantLambda {
    pub(crate) fn new() -> Self {
        Self(info(
            "patch-with-constant-lambda",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "`mock.patch` replaces a function with a lambda that returns a fixed value, where `return_value=` says the same",
        ))
    }
}

impl Default for PatchWithConstantLambda {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PatchWithConstantLambda {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("patch") || !cx.text().contains("lambda") {
            return;
        }
        let names = ["unittest.mock.patch", "mock.patch", "unittest.mock.patch.object", "mock.patch.object"];
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            let at = if name.ends_with("object") { 2 } else { 1 };
            let Some(lambda) = args.get(at, "new").map(unparen).filter(|l| l.kind() == LAMBDA_EXPR) else {
                continue;
            };
            let Some(value) = lambda.children().last() else { continue };
            let constant = !value.descendants().chain(std::iter::once(value)).any(|n| n.kind() == NAME)
                || value.kind() == tx0_python::kind::LITERAL;
            if constant {
                cx.report(lambda, "a lambda returning a fixed value can be `return_value=` on the mock")
                    .emit();
            }
        }
    }
}
