use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{EMPTY_STMT, IF_STMT};

use super::info;
use crate::syntax::recovered;

/// `if (user.isAdmin); grantAccess();`: a semicolon right after the condition is the whole
/// body of the `if`, so the statement after it runs every time. The semicolon was typed by
/// habit.
///
/// Reported are `if` statements whose branch, or whose `else` branch, is an empty
/// statement. An empty first branch followed by an `else`, as in `if (hidden) ; else
/// draw();`, is written that way on purpose and is not reported.
pub(crate) struct EmptyIfBody(RuleInfo);

impl EmptyIfBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-if-body",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an `if` or `else` branch is a lone `;`, so the code after it runs unconditionally",
        ))
    }
}

impl Default for EmptyIfBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyIfBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            let branches: Vec<_> = stmt.children().skip(1).collect();
            for (index, branch) in branches.iter().enumerate() {
                // `if (skip) ; else work();` leaves the first branch empty on purpose.
                let deliberate = index == 0 && branches.len() > 1;
                if branch.kind() != EMPTY_STMT || deliberate || recovered(stmt) {
                    continue;
                }
                cx.report(*branch, "this `;` is the whole branch; the next statement runs anyway").emit();
            }
        }
    }
}
