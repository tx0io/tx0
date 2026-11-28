use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info_with;
use crate::syntax::{ROUTINES, code_lines, routine_name};

/// A long routine does many things at once and is hard to read and test. Lines that hold
/// code count, from the routine's first token to its last; blank and comment-only lines
/// do not. The maximum is the parameter `max`, 150 by default.
pub(crate) struct RoutineLength(RuleInfo);

impl RoutineLength {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "routine-length",
            Tier::Strict,
            &["maintainability"],
            "a function, procedure or trigger has more lines of code than the configured maximum",
            &[("max", 150, "the most lines of code a routine may have")],
        ))
    }
}

impl Default for RoutineLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RoutineLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let routines: Vec<SyntaxNode<'_>> = ROUTINES.iter().flat_map(|k| cx.nodes_of(*k)).collect();
        for routine in routines {
            let lines = code_lines(cx.text(), routine);
            if i64::try_from(lines).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some((name, at)) = routine_name(routine) else { continue };
            super::report(cx, at, format!("`{name}` has {lines} lines of code, more than {max}")).emit();
        }
    }
}
