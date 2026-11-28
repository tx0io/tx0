use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::METHOD_CALL;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line, recovered, unparen};
use crate::types::names_class;

/// `Math.abs(key.hashCode()) % buckets` can be negative: the absolute value of
/// `Integer.MIN_VALUE` does not fit in an `int`, and `Math.abs` returns it unchanged. A hash
/// code or a random `int` or `long` is that value often enough to matter. `Math.floorMod`
/// gives a result that is never negative, and so does masking off the sign bit.
///
/// Reported is `Math.abs` of `hashCode()`, `System.identityHashCode`, `Objects.hashCode`,
/// `Objects.hash`, and of `nextInt()` and `nextLong()` without arguments, the random
/// numbers over the whole range.
pub(crate) struct AbsOfHash(RuleInfo);

impl AbsOfHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "abs-of-hash",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`Math.abs` of a hash code or random number, which can still be negative",
        ))
    }
}

impl Default for AbsOfHash {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AbsOfHash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            if !call.named("abs") || call.arg_count() != 1 || recovered(expr) {
                continue;
            }
            let Some(class) = call.receiver else { continue };
            if !names_class(&scopes, class, "java.lang.Math")
                && !names_class(&scopes, class, "java.lang.StrictMath")
            {
                continue;
            }
            let Some(inner) = call.arguments().next().map(unparen).and_then(Call::of) else { continue };
            let count = inner.arg_count();
            let on = |qualified: &str| inner.receiver.is_some_and(|r| names_class(&scopes, r, qualified));
            let hash = inner.named("hashCode") && (count == 0 || (count == 1 && on("java.util.Objects")));
            let what = if hash
                || inner.named("hash") && on("java.util.Objects")
                || inner.named("identityHashCode") && count == 1 && on("java.lang.System")
            {
                "a hash code"
            } else if (inner.named("nextInt") || inner.named("nextLong"))
                && count == 0
                && inner.receiver.is_some()
            {
                "a random number"
            } else {
                continue;
            };
            let text = one_line(cx, expr);
            cx.report(expr, format!("`{text}` is negative when {what} is the smallest value of its type"))
                .note("`Math.abs` returns `Integer.MIN_VALUE` and `Long.MIN_VALUE` unchanged; `Math.floorMod` or a mask of the sign bit gives a value that is never negative")
                .emit();
        }
    }
}
