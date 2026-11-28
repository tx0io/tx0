use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, EXCEPT_CLAUSE, EXPR_STMT, TRY_STMT};
use tx0_rule::{Context, Rule};

use crate::api::callee_last;

use super::info;

/// `try: f(); self.fail() except E: pass` spells out by hand what `with pytest.raises(E):` or
/// `with self.assertRaises(E):` do, and it is easy to get wrong, for example by catching the
/// failure's own exception.
pub(crate) struct TryFailInsteadOfRaises(RuleInfo);

impl TryFailInsteadOfRaises {
    pub(crate) fn new() -> Self {
        Self(info(
            "try-fail-instead-of-raises",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a test checks for an exception with `try`, a `fail` call and an `except`, where `pytest.raises` or `assertRaises` says it directly",
        ))
    }
}

impl Default for TryFailInsteadOfRaises {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TryFailInsteadOfRaises {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("fail(") {
            return;
        }
        for stmt in cx.nodes_of(TRY_STMT) {
            if !stmt.children().any(|c| c.kind() == EXCEPT_CLAUSE) {
                continue;
            }
            let Some(last) = stmt.child(BLOCK).and_then(|b| b.children().last()) else { continue };
            let fails = last.kind() == EXPR_STMT
                && last.first_child().is_some_and(|call| {
                    callee_last(call) == Some(b"fail")
                        && call
                            .first_child()
                            .is_some_and(|c| matches!(c.text(), b"self.fail" | b"pytest.fail" | b"fail"))
                });
            if fails {
                cx.report(
                    last,
                    "`try` with `fail` checks for an exception by hand; `raises` says it directly",
                )
                .emit();
            }
        }
    }
}
