use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BLOCK, CATCH_CLAUSE, EXPR_STMT, TRY_STMT};

use crate::syntax::Call;

/// `try { parse(""); fail(); } catch (ParseException e) {}` checks that a call throws, in
/// five lines and with a catch that looks like a swallowed error. `assertThrows` or
/// `assertThatThrownBy` state the expectation and return the exception for further checks.
///
/// Reported is a `try` whose block ends in a call of `fail` and that has a `catch`.
pub(crate) struct TryFailCatch(RuleInfo);

impl TryFailCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "try-fail-catch",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a test expects an exception with `try`, `fail()` and an empty `catch`, which an assertion of the thrown exception says directly",
        ))
    }
}

impl Default for TryFailCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TryFailCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(TRY_STMT) {
            if stmt.child(CATCH_CLAUSE).is_none() {
                continue;
            }
            let Some(last) = stmt.child(BLOCK).and_then(|b| b.children().last()) else { continue };
            let fails = last.kind() == EXPR_STMT
                && last.first_child().and_then(Call::of).is_some_and(|c| c.named("fail"));
            if fails {
                found.push(stmt);
            }
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(
                cx,
                keyword,
                "an assertion of the thrown exception would say this directly",
            );
        }
    }
}
