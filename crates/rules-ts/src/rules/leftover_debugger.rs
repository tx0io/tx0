use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{BLOCK, DEBUGGER_STMT, MODULE_BLOCK, SOURCE_FILE};

use super::info;

/// `debugger;` stops the program in a debugger whenever one is attached, which is meant
/// while debugging and not in code that is kept.
///
/// The fix removes the statement where it stands in a list of statements, which changes
/// nothing else the code does, and is safe.
pub(crate) struct LeftoverDebugger(RuleInfo);

impl LeftoverDebugger {
    pub(crate) fn new() -> Self {
        Self(info(
            "leftover-debugger",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "execution pauses at a `debugger` keyword left in the code",
        ))
    }
}

impl Default for LeftoverDebugger {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LeftoverDebugger {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DEBUGGER_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(DEBUGGER_STMT) {
            let report = cx.report(stmt, "remove this `debugger` statement");
            if stmt.parent().is_some_and(|p| [BLOCK, SOURCE_FILE, MODULE_BLOCK].contains(&p.kind())) {
                report.fix(Applicability::Safe, "remove the statement", vec![replace(stmt, "")]).emit();
            } else {
                report.emit();
            }
        }
    }
}
