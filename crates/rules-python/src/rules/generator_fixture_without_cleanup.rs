use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{EXPR_STMT, FROM_KW, YIELD_EXPR};
use tx0_rule::{Context, Rule};

use crate::defs::{body, own_nodes};
use crate::pytest::fixtures;

use super::info;

/// A generator fixture whose `yield` is its last statement has nothing to clean up; `return`
/// gives the value without the extra suspension and tells readers that no teardown exists.
/// Fixtures whose `yield` sits inside `with` or `try` do have teardown and are left alone, and
/// so is `yield from`, which hands over to another generator that may clean up after it.
pub(crate) struct GeneratorFixtureWithoutCleanup(RuleInfo);

impl GeneratorFixtureWithoutCleanup {
    pub(crate) fn new() -> Self {
        Self(info(
            "generator-fixture-without-cleanup",
            Tier::All,
            Level::Note,
            &["style"],
            "a pytest fixture ends with `yield` and has no teardown after it, where `return` says the same",
        ))
    }
}

impl Default for GeneratorFixtureWithoutCleanup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GeneratorFixtureWithoutCleanup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for def in fixtures(cx, &mut scopes) {
            let statements = body(def);
            let Some(last) = statements.last() else { continue };
            let yields = own_nodes(def).filter(|n| n.kind() == YIELD_EXPR).count();
            if yields == 1
                && last.kind() == EXPR_STMT
                && last
                    .first_child()
                    .is_some_and(|e| e.kind() == YIELD_EXPR && e.child_token(FROM_KW).is_none())
            {
                cx.report(*last, "nothing follows this `yield`, so `return` says the same").emit();
            }
        }
    }
}
