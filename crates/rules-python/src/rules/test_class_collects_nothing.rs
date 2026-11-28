use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, BLOCK, CLASS_DEF, FUNCTION_DEF};
use tx0_rule::{Context, Rule};

use crate::api::classes_based_on;
use crate::defs::name;
use crate::metrics::name_span;

use super::info;

/// `unittest` and pytest collect methods whose names start with `test`; a test case class
/// without one runs nothing and passes, which hides tests whose names were mistyped. Classes
/// that another class of the file extends, classes with further bases (whose tests come from
/// a mixin) and names that read as a base, such as those ending in `TestCase`, are left
/// alone.
pub(crate) struct TestClassCollectsNothing(RuleInfo);

impl TestClassCollectsNothing {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-class-collects-nothing",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `unittest.TestCase` subclass defines no test method and nothing in the file derives from it",
        ))
    }
}

impl Default for TestClassCollectsNothing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestClassCollectsNothing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("TestCase") {
            return;
        }
        let mut scopes = None;
        let bases = ["unittest.TestCase", "unittest.IsolatedAsyncioTestCase"];
        let classes = classes_based_on(cx, &mut scopes, &bases);
        for class in classes {
            let Some(own) = name(class) else { continue };
            let Some(body) = class.child(BLOCK) else { continue };
            let tests = body
                .children()
                .any(|c| c.kind() == FUNCTION_DEF && name(c).is_some_and(|n| n.starts_with(b"test")));
            let extended = cx.nodes_of(CLASS_DEF).any(|other| {
                other
                    .child(ARG_LIST)
                    .is_some_and(|list| list.children().any(|b| crate::api::last_name(b) == Some(own)))
            });
            let named_as_base = [b"Base".as_slice(), b"Mixin", b"Abstract", b"Common"]
                .iter()
                .any(|word| own.windows(word.len()).any(|w| w == *word));
            let sole_base = class.child(ARG_LIST).is_some_and(|l| l.children().count() == 1);
            if !tests
                && !extended
                && !named_as_base
                && sole_base
                && !own.ends_with(b"TestCase")
                && !crate::naming::is_stub(cx.path())
            {
                cx.report_span(
                    name_span(class),
                    crate::symbol(class),
                    "this test case has no method whose name starts with `test`",
                )
                .emit();
            }
        }
    }
}
