use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{METHOD_CALL, NEW_EXPR};

use super::test_code::test_methods;
use crate::syntax::Call;

/// A test that draws random input fails only for some values and passes on the next run.
/// Fixed inputs, or a seeded generator whose seed is printed, make failures repeatable.
///
/// Reported is `new Random()` without a seed, `Math.random()`, `UUID.randomUUID()` and
/// `ThreadLocalRandom.current()` inside a test method.
pub(crate) struct RandomTestData(RuleInfo);

impl RandomTestData {
    pub(crate) fn new() -> Self {
        Self(info(
            "random-test-data",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a test uses random values, so a failure may not happen again when the test is run to investigate it",
        ))
    }
}

impl Default for RandomTestData {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RandomTestData {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in test_methods(cx) {
            for node in method.descendants() {
                let random = if node.kind() == NEW_EXPR {
                    node.child(tx0_java::kind::CLASS_TYPE).and_then(crate::decl::simple_name)
                        == Some(b"Random")
                        && node.child(tx0_java::kind::ARG_LIST).is_some_and(|a| a.first_child().is_none())
                } else if node.kind() == METHOD_CALL {
                    Call::of(node).is_some_and(|c| {
                        let r = c.receiver.map(tx0_syntax::SyntaxNode::text).unwrap_or_default();
                        (c.named("random") && r == b"Math")
                            || (c.named("randomUUID") && r == b"UUID")
                            || (c.named("current") && r == b"ThreadLocalRandom")
                    })
                } else {
                    false
                };
                if random {
                    found.push(node);
                }
            }
        }
        for node in found {
            cx.report(node, "random data makes a failure of this test hard to repeat").emit();
        }
    }
}
