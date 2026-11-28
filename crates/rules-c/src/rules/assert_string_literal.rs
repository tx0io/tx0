use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::literal_string;

/// `assert("buffer is large enough")`: a string literal is a pointer that is never NULL,
/// so the assertion always holds and checks nothing. `assert(cond && "message")` or
/// `assert(!"unreachable")` was meant.
pub(crate) struct AssertStringLiteral(RuleInfo);

impl AssertStringLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-string-literal",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-571"],
            "`assert` is given only a string literal, so it always holds",
        ))
    }
}

impl Default for AssertStringLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertStringLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["assert"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"assert") {
            return;
        }
        for call in Calls::named(cx, &[b"assert"]) {
            let Some(args) = call.arguments() else { continue };
            let [arg] = args.as_slice() else { continue };
            if literal_string(*arg).is_none() || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(call.node, "a string literal is never NULL, so this assertion always holds")
                .note("write `assert(!\"...\")` to fail, or join the message to a condition with `&&`")
                .emit();
        }
    }
}
