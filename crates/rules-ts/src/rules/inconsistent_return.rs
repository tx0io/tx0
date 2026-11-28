use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, RETURN_STMT};

use super::{info, shape};
use crate::syntax::own_descendants;

/// Callers of a function that returns a value expect one. A bare `return;` on another path
/// gives `undefined`, which is easy to miss when the function is changed and often a
/// forgotten value.
///
/// Reported are functions that have both `return` statements with a value and `return`
/// statements without one.
pub(crate) struct InconsistentReturn(RuleInfo);

impl InconsistentReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "inconsistent-return",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a function returns a value on some paths and nothing on others",
        ))
    }
}

impl Default for InconsistentReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InconsistentReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for function in shape::functions(cx).collect::<Vec<_>>() {
            let Some(block) = function.child(BLOCK) else { continue };
            let returns: Vec<_> =
                own_descendants(block).into_iter().filter(|n| n.kind() == RETURN_STMT).collect();
            let with = returns.iter().any(|r| r.first_child().is_some());
            if let Some(bare) = returns.iter().find(|r| r.first_child().is_none()).filter(|_| with) {
                cx.report(*bare, "this returns nothing while other paths of the function return a value")
                    .emit();
            }
        }
    }
}
