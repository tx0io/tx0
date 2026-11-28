use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::method_call;
use crate::defs::own_nodes;
use crate::pytest::fixtures;

use super::info;

/// A generator fixture keeps setup and teardown in one function, in the order they run, and
/// shares local variables between them. `addfinalizer` callbacks are needed only for several
/// independent cleanups registered at run time.
pub(crate) struct FixtureAddfinalizer(RuleInfo);

impl FixtureAddfinalizer {
    pub(crate) fn new() -> Self {
        Self(info(
            "fixture-addfinalizer",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a pytest fixture registers its teardown with `request.addfinalizer`, where code after `yield` reads in order",
        ))
    }
}

impl Default for FixtureAddfinalizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FixtureAddfinalizer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("addfinalizer") {
            return;
        }
        let mut scopes = None;
        for def in fixtures(cx, &mut scopes) {
            for call in own_nodes(def).filter(|n| n.kind() == CALL_EXPR) {
                if matches!(method_call(call), Some((_, b"addfinalizer"))) {
                    cx.report(call, "this teardown can follow a `yield` in the fixture").emit();
                }
            }
        }
    }
}
