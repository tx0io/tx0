use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, FUNC_DECL, FUNC_LIT, IDENT, PARAM_DECL, PARAM_LIST};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::method_call;

/// ```go
/// func TestConfig(t *testing.T) {
///     t.Parallel()
///     t.Setenv("HOME", dir)
/// ```
/// The environment belongs to the whole process, so `testing` does not let a parallel test
/// change it: `Setenv` panics in a test that called `Parallel`, and `Parallel` panics in
/// one that called `Setenv`. The test runs either in parallel or with its own environment.
///
/// Reported is a call of `Setenv` or `Parallel` on the `*testing.T` parameter of a test
/// function or literal, in a test file, whose body also calls the other one on it.
pub(crate) struct ParallelTestSetsEnv(RuleInfo);

impl ParallelTestSetsEnv {
    pub(crate) fn new() -> Self {
        Self(info(
            "parallel-test-sets-env",
            Tier::Default,
            Level::Warning,
            &["bug", "test"],
            "a test calls both `t.Parallel` and `t.Setenv`, which panics",
        ))
    }
}

impl Default for ParallelTestSetsEnv {
    fn default() -> Self {
        Self::new()
    }
}

/// The name of the single parameter of a function whose type is written `*testing.T`.
fn testing_t(function: SyntaxNode<'_>) -> Option<&[u8]> {
    let params: Vec<_> = function.child(PARAM_LIST)?.children().filter(|p| p.kind() == PARAM_DECL).collect();
    let [param] = params[..] else { return None };
    let ty = param.children().last()?;
    (ty.text() == b"*testing.T")
        .then(|| param.child_token(IDENT).map(tx0_syntax::SyntaxToken::text))
        .flatten()
}

impl Rule for ParallelTestSetsEnv {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !cx.path().ends_with("_test.go") || !text.contains("Setenv(") || !text.contains("Parallel()") {
            return;
        }
        for function in cx.nodes_of(FUNC_DECL).chain(cx.nodes_of(FUNC_LIT)) {
            let Some(t) = testing_t(function) else { continue };
            let Some(body) = function.child(BLOCK) else { continue };
            // Calls in nested function literals belong to those, which may be subtests.
            let calls: Vec<_> = body
                .descendants()
                .filter(|n| n.ancestors().take_while(|a| *a != function).all(|a| a.kind() != FUNC_LIT))
                .filter_map(|n| match method_call(n) {
                    Some((receiver, method @ (b"Setenv" | b"Parallel"))) if receiver.text() == t => {
                        Some((n, method))
                    }
                    _ => None,
                })
                .collect();
            let parallel = calls.iter().any(|(_, m)| *m == b"Parallel");
            if !parallel {
                continue;
            }
            for (call, _) in calls.iter().filter(|(_, m)| *m == b"Setenv") {
                cx.report(*call, "`Setenv` in a parallel test panics")
                    .note("drop `t.Parallel()`, or pass the setting another way")
                    .emit();
            }
        }
    }
}
