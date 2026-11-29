use tx0_cpp::kind::{LITERAL, STRING_CONCAT, STRING_LITERAL};

use crate::facts::Calls;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `assert("unreachable")` tests the address of the literal, which is never null, so the
/// assertion never fires. `assert(!"unreachable")` or `assert(false && "unreachable")` fail as
/// intended.
pub(crate) struct AssertAlwaysTrue(RuleInfo);

impl AssertAlwaysTrue {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-always-true",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`assert` is given a string literal alone, which is a non-null pointer and never fails",
        ))
    }
}

impl Default for AssertAlwaysTrue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertAlwaysTrue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in Calls::named(cx, &[b"assert"]) {
            let Some(arguments) = call.arguments() else { continue };
            let [only] = arguments.as_slice() else { continue };
            let only = unparen(*only);
            let literal = only.kind() == STRING_CONCAT
                || (only.kind() == LITERAL && only.first_token().is_some_and(|t| t.kind() == STRING_LITERAL));
            if !literal {
                continue;
            }
            cx.report(call.node, "this assertion tests a string literal, which is always true")
                .note("write `assert(!\"...\")` or `assert(false && \"...\")` for an assertion that fails")
                .emit();
        }
    }
}
