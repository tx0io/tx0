use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BLOCK, CATCH_CLAUSE, METHOD_CALL, TRY_STMT};

use crate::decl;
use crate::syntax::Call;

/// Test frameworks report a failure by throwing `AssertionError`. A `catch` of that class,
/// or of `Error` or `Throwable`, around an assertion swallows the failure, and the test
/// passes whatever the assertion found.
///
/// Reported is a call of `fail` or of a method whose name starts with `assert` inside the
/// block of such a `try`.
pub(crate) struct AssertionCaughtAsError(RuleInfo);

impl AssertionCaughtAsError {
    pub(crate) fn new() -> Self {
        Self(info(
            "assertion-caught-as-error",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an assertion runs in a `try` whose `catch` takes `AssertionError`, `Error` or `Throwable`, so a failing assertion is caught instead of failing the test",
        ))
    }
}

impl Default for AssertionCaughtAsError {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertionCaughtAsError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(TRY_STMT) {
            let catches = stmt.children().filter(|c| c.kind() == CATCH_CLAUSE).any(|c| {
                decl::caught_types(c)
                    .into_iter()
                    .filter_map(decl::simple_name)
                    .any(|n| matches!(n, b"AssertionError" | b"Error" | b"Throwable"))
            });
            if !catches {
                continue;
            }
            let Some(block) = stmt.child(BLOCK) else { continue };
            let assertion = block.descendants().filter(|d| d.kind() == METHOD_CALL).find(|d| {
                Call::of(*d).is_some_and(|c| c.named("fail") || c.name.text().starts_with(b"assert"))
                    && !crate::syntax::enclosing(*d).take_while(|a| *a != block).any(|a| a.kind() == TRY_STMT)
            });
            if let Some(call) = assertion {
                found.push(call);
            }
        }
        for call in found {
            cx.report(call, "a failure of this assertion is caught by the handler below").emit();
        }
    }
}
