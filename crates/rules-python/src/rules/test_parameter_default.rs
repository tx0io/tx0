use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, PARAM};
use tx0_rule::{Context, Rule};

use crate::defs::{Params, class_of, has_default};
use crate::pytest::is_test;

use super::info;

/// pytest treats parameters with defaults as ordinary arguments: no fixture of that name is
/// looked up and `parametrize` cannot set it. The default is what every run uses, which is
/// rarely what the parameter suggests. Methods of `unittest` classes are left alone.
pub(crate) struct TestParameterDefault(RuleInfo);

impl TestParameterDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-parameter-default",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a test function gives a parameter a default value, so pytest neither injects a fixture for it nor parametrizes it",
        ))
    }
}

impl Default for TestParameterDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestParameterDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::pytest::is_test_module(cx) {
            return;
        }
        if !cx.text().contains("def test") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            if !is_test(def) || class_of(def).is_some_and(|c| c.text().windows(8).any(|w| w == b"TestCase")) {
                continue;
            }
            let Some(params) = Params::of(def) else { continue };
            for param in params.positional.iter().chain(&params.keyword_only).filter(|p| p.kind() == PARAM) {
                if has_default(*param) {
                    cx.report(*param, "pytest does not fill a test parameter that has a default").emit();
                }
            }
        }
    }
}
