use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, FUNCTION_DEF, IDENT, PARAM};
use tx0_rule::{Context, Rule};

use crate::defs::Params;

use super::info;

/// asyncio, Trio and `AnyIO` let the caller wrap any awaited call in `asyncio.timeout`,
/// `trio.move_on_after` or `anyio.fail_after`, which cancels cleanly and composes with other
/// deadlines. A `timeout` parameter that each async function handles itself duplicates that,
/// usually less reliably.
pub(crate) struct AsyncTimeoutParameter(RuleInfo);

impl AsyncTimeoutParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-timeout-parameter",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "an `async` function takes a `timeout` parameter, where callers can bound it with a timeout scope instead",
        ))
    }
}

impl Default for AsyncTimeoutParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncTimeoutParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("timeout") || !cx.text().contains("async def") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            if def.child_token(ASYNC_KW).is_none() {
                continue;
            }
            let Some(params) = Params::of(def) else { continue };
            for param in params.positional.iter().chain(&params.keyword_only).filter(|p| p.kind() == PARAM) {
                if param.child_token(IDENT).is_some_and(|t| t.text() == b"timeout") {
                    cx.report(*param, "callers can bound this coroutine with a timeout scope instead").emit();
                }
            }
        }
    }
}
