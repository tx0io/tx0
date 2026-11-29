use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, PARAM};
use tx0_rule::{Context, Rule};
use tx0_syntax::NodeId;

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
        if !cx.text_has("def test") {
            return;
        }
        // Whether the text of each class names `TestCase`, looked up once per class rather
        // than once per test method.
        let mut unittest: HashMap<NodeId, bool> = HashMap::new();
        for def in cx.nodes_of(FUNCTION_DEF) {
            if !is_test(def) {
                continue;
            }
            if let Some(class) = class_of(def)
                && *unittest
                    .entry(class.id())
                    .or_insert_with(|| class.text().windows(8).any(|w| w == b"TestCase"))
            {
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
