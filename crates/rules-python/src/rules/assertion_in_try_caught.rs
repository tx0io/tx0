use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, CALL_EXPR, EXCEPT_CLAUSE, FUNCTION_DEF, RAISE_STMT, TRY_STMT};
use tx0_rule::{Context, Rule};

use crate::api::callee_last;
use crate::pytest::{is_assertion, is_test};

use super::info;

/// A failed `assert` or `self.assert...` raises `AssertionError`. Inside a `try` with a
/// handler for `AssertionError`, `Exception`, `BaseException` or a bare `except`, that error is
/// caught and the test goes on as if the check had passed. Checked are functions whose names
/// start with `test`; handlers that raise again or call `fail` are left alone.
pub(crate) struct AssertionInTryCaught(RuleInfo);

impl AssertionInTryCaught {
    pub(crate) fn new() -> Self {
        Self(info(
            "assertion-in-try-caught",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a test asserts inside a `try` whose handler catches `AssertionError`, so the assertion can never fail the test",
        ))
    }
}

impl Default for AssertionInTryCaught {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertionInTryCaught {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::pytest::is_test_module(cx) {
            return;
        }
        if !cx.text().contains("assert") {
            return;
        }
        for stmt in cx.nodes_of(TRY_STMT) {
            let Some(function) = stmt.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { continue };
            if !is_test(function) {
                continue;
            }
            let catches = stmt.children().filter(|c| c.kind() == EXCEPT_CLAUSE).any(|clause| {
                // A handler that raises again or fails the test still reports the failure.
                let reports = clause.child(BLOCK).is_some_and(|b| {
                    b.descendants().any(|n| {
                        n.kind() == RAISE_STMT || n.kind() == CALL_EXPR && callee_last(n) == Some(b"fail")
                    })
                });
                if reports {
                    return false;
                }
                match clause.first_child().filter(|c| c.kind() != BLOCK) {
                    None => true,
                    Some(types) => {
                        let text = types.text();
                        [b"AssertionError".as_slice(), b"Exception", b"BaseException"]
                            .iter()
                            .any(|name| text.windows(name.len()).any(|w| w == *name))
                    }
                }
            });
            if !catches {
                continue;
            }
            let Some(body) = stmt.child(BLOCK) else { continue };
            for assertion in body.children().filter(|s| is_assertion(*s)) {
                cx.report(
                    assertion,
                    "the `except` of this `try` catches the `AssertionError` this check raises",
                )
                .emit();
            }
        }
    }
}
