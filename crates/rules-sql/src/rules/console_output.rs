use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CALL_EXPR, NAME_REF};

use super::info;
use crate::syntax::parts;

/// `DBMS_OUTPUT.PUT_LINE` in stored code writes to a buffer that only an interactive
/// client reads; in production the output is lost, and a large amount fills the buffer.
/// A logging table or framework keeps what matters.
pub(crate) struct ConsoleOutput(RuleInfo);

impl ConsoleOutput {
    pub(crate) fn new() -> Self {
        Self(info(
            "console-output",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "stored code writes to `DBMS_OUTPUT`",
        ))
    }
}

impl Default for ConsoleOutput {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConsoleOutput {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child().filter(|c| c.kind() == NAME_REF) else { continue };
            let names = parts(callee);
            if names.first().is_some_and(|n| n == "dbms_output")
                && crate::syntax::in_procedural_code(call)
                && call.ancestors().any(|a| crate::syntax::ROUTINES.contains(&a.kind()))
            {
                super::report(cx, call, "output to `DBMS_OUTPUT` is lost outside an interactive client")
                    .emit();
            }
        }
    }
}
