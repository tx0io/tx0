use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, IDENT, PARAM};
use tx0_rule::{Context, Rule};

use crate::defs::Params;
use crate::pytest::is_test;

use super::info;

/// The factory fixtures are session scoped and meant for fixtures of wider scope. A test that
/// uses them makes directories that it has to name and keep apart itself; `tmp_path` gives
/// each test a fresh directory.
pub(crate) struct TempFactoryInTest(RuleInfo);

impl TempFactoryInTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "temp-factory-in-test",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a test asks for `tmp_path_factory` or `tmpdir_factory`, the session-wide fixtures, where `tmp_path` gives it its own directory",
        ))
    }
}

impl Default for TempFactoryInTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TempFactoryInTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::pytest::is_test_module(cx) {
            return;
        }
        if !cx.text().contains("_factory") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            if !is_test(def) {
                continue;
            }
            let Some(params) = Params::of(def) else { continue };
            for param in params.positional.iter().filter(|p| p.kind() == PARAM) {
                let Some(name) = param.child_token(IDENT) else { continue };
                if matches!(name.text(), b"tmp_path_factory" | b"tmpdir_factory") {
                    cx.report(*param, "this test can use `tmp_path` instead of a session-wide factory")
                        .emit();
                }
            }
        }
    }
}
