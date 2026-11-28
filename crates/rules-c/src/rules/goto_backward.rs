use tx0_c::kind::{FUNCTION_DEF, GOTO_STMT, LABEL, NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `again: ... goto again;`: a jump backwards builds a loop that no `for`, `while` or
/// `do` names, so its condition and its body have to be pieced together from labels.
pub(crate) struct GotoBackward(RuleInfo);

impl GotoBackward {
    pub(crate) fn new() -> Self {
        Self(info(
            "goto-backward",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a `goto` jumps back to a label above it, making a loop out of jumps",
        ))
    }
}

impl Default for GotoBackward {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GotoBackward {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(GOTO_STMT).collect();
        for stmt in found {
            let Some(target) = stmt.child(NAME) else { continue };
            let Some(function) = stmt.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { continue };
            let start = stmt.text_range().start;
            let backward = function.descendants().filter(|n| n.kind() == LABEL).any(|label| {
                label.text_range().start < start
                    && label.child(NAME).is_some_and(|n| n.text() == target.text())
            });
            if backward {
                let name = String::from_utf8_lossy(target.text()).into_owned();
                cx.report(stmt, format!("this `goto` jumps back to `{name}`"))
                    .note("write the loop as a loop")
                    .emit();
            }
        }
    }
}
