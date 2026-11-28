use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXCEPTION_HANDLER, NULL_STMT, STMT_LIST};

use super::{handles_others, info};
use crate::syntax::statements;

/// `WHEN OTHERS THEN NULL` catches every error and does nothing with it: the caller never
/// learns that the work failed, and no one can find out why. A handler that cannot do
/// anything useful had better let the error through.
pub(crate) struct WhenOthersThenNull(RuleInfo);

impl WhenOthersThenNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "when-others-then-null",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a `WHEN OTHERS` handler does nothing, so every error is silently discarded",
        ))
    }
}

impl Default for WhenOthersThenNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WhenOthersThenNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for handler in cx.nodes_of(EXCEPTION_HANDLER) {
            if !handles_others(handler) {
                continue;
            }
            let Some(list) = handler.child(STMT_LIST) else { continue };
            let mut body = statements(list).peekable();
            if body.peek().is_some() && body.all(|s| s.kind() == NULL_STMT) {
                super::report(cx, handler, "this handler discards every error").emit();
            }
        }
    }
}
