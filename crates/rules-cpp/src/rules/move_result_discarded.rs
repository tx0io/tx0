use tx0_cpp::kind::EXPR_STMT;

use crate::cxx::{std_calls, text};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::move(x);` only casts `x` to an rvalue reference; without a use of the result nothing is
/// moved and `x` is unchanged.
pub(crate) struct MoveResultDiscarded(RuleInfo);

impl MoveResultDiscarded {
    pub(crate) fn new() -> Self {
        Self(info(
            "move-result-discarded",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`std::move(x)` stands alone as a statement and has no effect",
        ))
    }
}

impl Default for MoveResultDiscarded {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MoveResultDiscarded {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (call, _) in std_calls(cx, &["move"]) {
            let statement = call.call.parent().is_some_and(|p| p.kind() == EXPR_STMT);
            let Some(arguments) = call.arguments() else { continue };
            // `std::move(first, last, out)` is the algorithm, whose result may be dropped.
            if !statement || arguments.len() != 1 {
                continue;
            }
            let operand = text(cx, arguments[0]);
            cx.report(call.call, format!("`std::move({operand})` has no effect by itself"))
                .note("nothing is moved until the result is used, as in `auto y = std::move(x);`")
                .emit();
        }
    }
}
