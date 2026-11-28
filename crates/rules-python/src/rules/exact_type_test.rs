use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BANG_EQ, CALL_EXPR, COMPARE_EXPR, EQ_EQ};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{builtin_callee, only_argument};
use crate::scope::Scopes;
use crate::syntax::unparen;

use super::info;

/// `type(x) == Foo` asks the class `Foo` whether it equals another class, which a metaclass
/// can answer as it likes, and it rejects subclasses. `isinstance(x, Foo)` accepts
/// subclasses, and `type(x) is Foo` tests for exactly that class. Reported are comparisons
/// where one side is a call of the builtin `type` with one argument.
pub(crate) struct ExactTypeTest(RuleInfo);

impl ExactTypeTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "exact-type-test",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "the type of a value is compared with `==` or `!=`",
        ))
    }
}

impl Default for ExactTypeTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExactTypeTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPARE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for compare in cx.nodes_of(COMPARE_EXPR) {
            if !compare.child_tokens().any(|t| t.kind() == EQ_EQ || t.kind() == BANG_EQ) {
                continue;
            }
            let calls: Vec<_> = compare
                .children()
                .map(unparen)
                .filter(|c| c.kind() == CALL_EXPR && only_argument(*c).is_some())
                .collect();
            if calls.is_empty() {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if calls.iter().any(|c| builtin_callee(scopes, *c) == Some("type")) {
                cx.report(compare, "types are compared with `==`; `isinstance` or `is` says what is meant")
                    .emit();
            }
        }
    }
}
