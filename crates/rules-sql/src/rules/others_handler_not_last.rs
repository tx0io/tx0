use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXCEPTION_HANDLER, EXCEPTION_SECTION};

use super::{handles_others, info};

/// `WHEN OTHERS` must be the last handler of a block: it catches every error, so handlers
/// after it would never run, and Oracle rejects the block.
pub(crate) struct OthersHandlerNotLast(RuleInfo);

impl OthersHandlerNotLast {
    pub(crate) fn new() -> Self {
        Self(info(
            "others-handler-not-last",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a `WHEN OTHERS` handler is followed by other handlers",
        ))
    }
}

impl Default for OthersHandlerNotLast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OthersHandlerNotLast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for section in cx.nodes_of(EXCEPTION_SECTION) {
            let handlers: Vec<_> = section.children().filter(|h| h.kind() == EXCEPTION_HANDLER).collect();
            if let Some(at) = handlers.iter().position(|h| handles_others(*h))
                && at + 1 < handlers.len()
            {
                super::report(
                    cx,
                    handlers[at],
                    "`WHEN OTHERS` must come last; the handlers after it never run",
                )
                .emit();
            }
        }
    }
}
