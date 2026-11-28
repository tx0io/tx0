use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::EXPR_STMT;

use crate::syntax::{Call, unparen};

/// `assertThat(user.isActive());` with `AssertJ` or Truth only wraps the value: nothing is
/// checked until a method such as `isTrue()` is called on the result. In the same way,
/// Mockito's `when(mock.find(id));` without `thenReturn` stubs nothing, and
/// `verify(mock);` without a method call verifies nothing.
///
/// Reported is a statement that consists only of a call of `assertThat` with one argument,
/// in a file that imports `AssertJ` or Truth, or of `when`, `given` or `verify`, in a file
/// that imports Mockito.
pub(crate) struct UnfinishedTestCheck(RuleInfo);

impl UnfinishedTestCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "unfinished-test-check",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an assertion or mock setup is started but never completed, so it checks or does nothing",
        ))
    }
}

impl Default for UnfinishedTestCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnfinishedTestCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = crate::scope::Scopes::of(cx);
        let imports = |prefix: &str| scopes.imports().iter().any(|i| i.path.starts_with(prefix));
        let fluent = imports("org.assertj") || imports("com.google.common.truth");
        let mockito = imports("org.mockito");
        let mut found = Vec::new();
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().map(unparen).and_then(Call::of) else { continue };
            if call.arg_count() == 0 {
                continue;
            }
            let receiver_ok = call.receiver.is_none_or(|r| {
                r.kind() == tx0_java::kind::NAME_REF
                    && r.first_token().is_some_and(|t| t.text().first().is_some_and(u8::is_ascii_uppercase))
            });
            let message = if (call.named("assertThat") || call.named("assertThatCode"))
                && fluent
                && call.arg_count() == 1
            {
                "this assertion checks nothing until a method such as `isTrue()` is called on it"
            } else if (call.named("when") || call.named("given")) && mockito && call.arg_count() == 1 {
                "this stubbing does nothing without `thenReturn`, `thenThrow` or `thenAnswer`"
            } else if call.named("verify") && mockito && call.arg_count() <= 2 {
                "this verifies nothing until the expected method is called on the result"
            } else {
                continue;
            };
            if receiver_ok {
                found.push((stmt, message));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
