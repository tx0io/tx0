use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// A `PendingIntent` created with flags `0` is mutable on older Android versions, so the app
/// that receives it can fill in or change the intent and act with this app's identity. Since
/// Android 12 the call throws unless `FLAG_IMMUTABLE` or `FLAG_MUTABLE` is given. Reported when
/// the flags are a literal or name neither.
pub(crate) struct MutablePendingIntent(RuleInfo);

impl MutablePendingIntent {
    pub(crate) fn new() -> Self {
        Self(info(
            "pending-intent-without-mutability",
            Tier::Recommended,
            Level::Warning,
            &["security", "android", "cwe-927"],
            "a `PendingIntent` is created without saying whether it is immutable",
        ))
    }
}

impl Default for MutablePendingIntent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutablePendingIntent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(
                name,
                "getActivity" | "getBroadcast" | "getService" | "getForegroundService" | "getActivities"
            ) {
                continue;
            }
            if !call.receiver().is_some_and(|r| names(r, "PendingIntent")) {
                continue;
            }
            let Some(flags) = call.arg(3, "flags") else { continue };
            let flags_text = text(flags);
            let says = flags_text.contains("FLAG_IMMUTABLE") || flags_text.contains("FLAG_MUTABLE");
            if says || !plain_flags(flags) {
                continue;
            }
            cx.report(flags, "the pending intent does not say whether it is immutable")
                .note("add `PendingIntent.FLAG_IMMUTABLE`, or `FLAG_MUTABLE` if it must change")
                .emit();
        }
    }
}

/// Whether flags are written out: integer literals and `FLAG_` constants joined with `or`.
fn plain_flags(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        LITERAL => int_value(expr).is_some(),
        NAME_REF | DOT_EXPR => expr.last_token().is_some_and(|t| token_text(t).starts_with("FLAG_")),
        BINARY_EXPR => {
            operator(expr).is_some_and(|op| token_text(op) == "or") && expr.children().all(plain_flags)
        }
        _ => false,
    }
}
