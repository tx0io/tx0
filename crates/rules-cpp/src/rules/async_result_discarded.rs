use tx0_cpp::kind::EXPR_STMT;

use crate::cxx::std_calls;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::async(f);` as a statement: the returned future is destroyed at the end of the
/// statement, and the destructor of a future from `std::async` blocks until the task is done.
/// The task does not run in the background as written.
pub(crate) struct AsyncResultDiscarded(RuleInfo);

impl AsyncResultDiscarded {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-result-discarded",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "the future that `std::async` returns is dropped, and its destructor waits for the task, so the call runs synchronously",
        ))
    }
}

impl Default for AsyncResultDiscarded {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncResultDiscarded {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (call, _) in std_calls(cx, &["async"]) {
            if call.call.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            cx.report(call.call, "the future of `std::async` is dropped, which waits for the task to finish")
                .note("keep the future in a variable and wait for it where the result is needed")
                .emit();
        }
    }
}
