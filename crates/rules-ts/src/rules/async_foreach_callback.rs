use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARROW_FUNCTION, ASYNC_KW, CALL_EXPR, FUNCTION_EXPR};

use super::info;
use crate::syntax::{arguments, callee_name, member, recovered, unparen};

/// `items.forEach(async (item) => { await save(item); })`: `forEach` ignores what its
/// callback returns, so the promises of an async callback are dropped. The loop does not
/// wait for them, the code after it runs before they finish, and their rejections are not
/// handled anywhere.
///
/// `for (const item of items)` with `await` runs them in turn, and `Promise.all` with
/// `map` runs them together and waits for all.
pub(crate) struct AsyncForeachCallback(RuleInfo);

impl AsyncForeachCallback {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-foreach-callback",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an async function passed to `forEach` runs without anyone awaiting its promise",
        ))
    }
}

impl Default for AsyncForeachCallback {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncForeachCallback {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["forEach"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Only calls of `forEach` are looked at.
        let text = cx.text();
        if !text.contains("forEach") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if callee_name(call) != Some("forEach") || call.first_child().and_then(member).is_none() {
                continue;
            }
            let Some(callback) = arguments(call).first().map(|a| unparen(*a)) else { continue };
            let function = callback.kind() == ARROW_FUNCTION || callback.kind() == FUNCTION_EXPR;
            let Some(keyword) = callback.child_token(ASYNC_KW).filter(|_| function) else { continue };
            if recovered(call) {
                continue;
            }
            cx.report_span(
                crate::syntax::token_span(keyword),
                crate::symbol(callback),
                "`forEach` does not wait for this async callback",
            )
            .note("use `for...of` with `await`, or `await Promise.all(items.map(...))`")
            .emit();
        }
    }
}
