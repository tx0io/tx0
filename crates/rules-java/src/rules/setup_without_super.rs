use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, EXTENDS_CLAUSE, METHOD_DECL, NAME, SUPER_EXPR};

use crate::decl;
use crate::syntax::Call;

/// In `JUnit` 3, a base test case prepares and cleans up in `setUp` and `tearDown`. A subclass
/// that overrides them without `super.setUp()` or `super.tearDown()` skips that work.
///
/// Reported is `setUp` or `tearDown` without parameters in a class that extends a class
/// whose name ends in `TestCase`, when its body does not call the same method on `super`.
pub(crate) struct SetupWithoutSuper(RuleInfo);

impl SetupWithoutSuper {
    pub(crate) fn new() -> Self {
        Self(info(
            "setup-without-super",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a JUnit 3 test case overrides `setUp` or `tearDown` without calling the method of its superclass",
        ))
    }
}

impl Default for SetupWithoutSuper {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SetupWithoutSuper {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let test_case = class
                .child(EXTENDS_CLAUSE)
                .and_then(|c| c.children().next())
                .and_then(decl::simple_name)
                .is_some_and(|n| n.ends_with(b"TestCase"));
            if !test_case {
                continue;
            }
            for method in decl::members(class).filter(|m| m.kind() == METHOD_DECL) {
                let Some(name) = decl::name(method).filter(|n| *n == b"setUp" || *n == b"tearDown") else {
                    continue;
                };
                if !decl::parameters(method).is_empty() {
                    continue;
                }
                let calls_super = method
                    .descendants()
                    .filter_map(Call::of)
                    .any(|c| c.name.text() == name && c.receiver.is_some_and(|r| r.kind() == SUPER_EXPR));
                if !calls_super {
                    found.push(method);
                }
            }
        }
        for method in found {
            cx.report(method.child(NAME).unwrap_or(method), "the superclass's method is not called").emit();
        }
    }
}
