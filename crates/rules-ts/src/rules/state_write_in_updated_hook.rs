use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, EXPR_STMT, THIS_EXPR};

use super::{info, vue};
use crate::syntax::{member, operation, unparen};

/// `updated` runs after every render caused by a change of state. Assigning state there
/// unconditionally causes another render, which runs `updated` again, in a loop that only
/// ends when the value stops changing, if ever.
///
/// Reported are assignments to `this.name` that are statements directly in the body of the
/// `updated` option.
pub(crate) struct StateWriteInUpdatedHook(RuleInfo);

impl StateWriteInUpdatedHook {
    pub(crate) fn new() -> Self {
        Self(info(
            "state-write-in-updated-hook",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the `updated` hook of a Vue component assigns component state unconditionally, which renders again without end",
        ))
    }
}

impl Default for StateWriteInUpdatedHook {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StateWriteInUpdatedHook {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            let Some(body) =
                vue::member(options, "updated").and_then(vue::value).and_then(|f| f.child(BLOCK))
            else {
                continue;
            };
            for statement in body.children().filter(|s| s.kind() == EXPR_STMT) {
                let Some(op) = statement.first_child().map(unparen).and_then(operation) else { continue };
                if op.operator.ends_with('=')
                    && member(op.left).is_some_and(|(o, _)| unparen(o).kind() == THIS_EXPR)
                {
                    cx.report(op.left, "this changes state after every render, which renders again").emit();
                }
            }
        }
    }
}
