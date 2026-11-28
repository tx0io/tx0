use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, FUNC_DECL, IDENT, PARAM_DECL, PARAM_LIST, RECEIVER};
use tx0_rule::{Context, Rule};

use super::info;

/// `func BenchmarkParse(b *testing.B) { parse(input) }`: the benchmark runs its body with
/// growing values of `b.N` and divides the time by it, so a body that does the work once,
/// whatever `b.N` is, reports a time per operation that shrinks towards zero. The work goes
/// in a loop over `b.N`, or `for b.Loop()`.
///
/// Reported is a function `Benchmark...` in a test file with one parameter of type
/// `*testing.B` whose body never mentions `N`, `Loop`, `Run` or `RunParallel` of it.
pub(crate) struct BenchmarkIgnoresN(RuleInfo);

impl BenchmarkIgnoresN {
    pub(crate) fn new() -> Self {
        Self(info(
            "benchmark-ignores-n",
            Tier::Default,
            Level::Warning,
            &["bug", "test"],
            "a benchmark does its work once instead of `b.N` times, so its timing means nothing",
        ))
    }
}

impl Default for BenchmarkIgnoresN {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BenchmarkIgnoresN {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.path().ends_with("_test.go") || !cx.text().contains("func Benchmark") {
            return;
        }
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(name) = function.child_token(IDENT) else { continue };
            if !name.text().starts_with(b"Benchmark") || function.child(RECEIVER).is_some() {
                continue;
            }
            let params: Vec<_> = function
                .child(PARAM_LIST)
                .map(|l| l.children().filter(|p| p.kind() == PARAM_DECL).collect())
                .unwrap_or_default();
            let [param] = params[..] else { continue };
            if param.children().last().is_none_or(|t| t.text() != b"*testing.B") {
                continue;
            }
            let Some(b) = param.child_token(IDENT) else { continue };
            let Some(body) = function.child(BLOCK) else { continue };
            let uses = body.descendants().any(|n| {
                n.kind() == tx0_go::kind::SELECTOR_EXPR
                    && n.first_child().is_some_and(|r| r.text() == b.text())
                    && n.child_token(IDENT)
                        .is_some_and(|m| matches!(m.text(), b"N" | b"Loop" | b"Run" | b"RunParallel"))
            });
            // A body that hands `b` to a helper may loop there.
            let handed = body
                .descendants()
                .any(|n| n.kind() == tx0_go::kind::ARG_LIST && n.children().any(|a| a.text() == b.text()));
            if !uses && !handed {
                cx.report(param, "the benchmark never uses `b.N`, so the work runs once")
                    .note("loop over `b.N`, or use `for b.Loop()`")
                    .emit();
            }
        }
    }
}
