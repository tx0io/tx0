use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{FIELD_DECL, METHOD_CALL};

use super::test_code::test_methods;
use crate::syntax::Call;

/// With `thrown.expect(...)`, the test ends at the exception. Assertions written after the
/// call that throws are never reached, so they check nothing while looking as if they did.
///
/// Reported is an assertion call after a call of `expect` or `expectMessage` on a field
/// of type `ExpectedException`, in the same test method.
pub(crate) struct ExpectedExceptionMixed(RuleInfo);

impl ExpectedExceptionMixed {
    pub(crate) fn new() -> Self {
        Self(info(
            "expected-exception-mixed",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a test sets up an expected exception through a JUnit 4 rule and then asserts after the call that throws, so those assertions never run",
        ))
    }
}

impl Default for ExpectedExceptionMixed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExpectedExceptionMixed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let rules: Vec<Vec<u8>> = cx
            .nodes_of(FIELD_DECL)
            .filter(|f| {
                crate::scope::type_child(*f).and_then(crate::decl::simple_name) == Some(b"ExpectedException")
            })
            .flat_map(|f| {
                f.children()
                    .filter(|d| d.kind() == tx0_java::kind::DECLARATOR)
                    .filter_map(|d| d.child(tx0_java::kind::NAME))
                    .map(|n| n.text().to_vec())
                    .collect::<Vec<_>>()
            })
            .collect();
        if rules.is_empty() {
            return;
        }
        let mut found = Vec::new();
        for method in test_methods(cx) {
            let mut armed = false;
            for call_node in method.descendants().filter(|d| d.kind() == METHOD_CALL) {
                let Some(call) = Call::of(call_node) else { continue };
                let receiver = call.receiver.map(|r| r.text().to_vec());
                if (call.named("expect") || call.named("expectMessage"))
                    && receiver.is_some_and(|r| rules.contains(&r))
                {
                    armed = true;
                    continue;
                }
                if armed && call.name.text().starts_with(b"assert") {
                    found.push(call_node);
                    break;
                }
            }
        }
        for node in found {
            cx.report(node, "this assertion comes after the call expected to throw and never runs").emit();
        }
    }
}
