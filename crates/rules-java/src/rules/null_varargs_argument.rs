use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LITERAL, NULL_KW};

use super::support::calls_named;
use crate::syntax::unparen;

/// `method.invoke(target, null)` passes `null` as the array of arguments, which works only
/// for a method without parameters and reads as if it passed one null argument.
/// `getMethod(name, null)` likewise. Writing no argument, or `(Object) null`, says which is
/// meant.
///
/// Reported is a bare `null` as the only variable argument of `invoke`, `getMethod`,
/// and `getDeclaredMethod`.
pub(crate) struct NullVarargsArgument(RuleInfo);

impl NullVarargsArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-varargs-argument",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`null` alone is passed where a reflective method expects variable arguments, so it stands for the whole array rather than one null element",
        ))
    }
}

impl Default for NullVarargsArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullVarargsArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["invoke", "getMethod", "getDeclaredMethod"]) {
            if call.arg_count() != 2 || call.receiver.is_none() {
                continue;
            }
            let last = call.arguments().last().map(unparen);
            if last
                .is_some_and(|l| l.kind() == LITERAL && l.first_token().is_some_and(|t| t.kind() == NULL_KW))
            {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this `null` stands for the whole array of arguments").emit();
        }
    }
}
