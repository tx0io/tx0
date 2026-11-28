use crate::syntax::{calls_named, enclosing_body, name};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Environment.Exit` stops the process at once: callers get no chance to clean up, `finally`
/// blocks of other threads do not run, and code that hosts the library, such as a test
/// runner or a web server, dies with it. Throwing an exception, or returning an exit code to
/// `Main`, leaves the decision to the program.
pub(crate) struct ProcessExitInLibrary(RuleInfo);

impl ProcessExitInLibrary {
    pub(crate) fn new() -> Self {
        Self(info(
            "process-exit-in-library",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`Environment.Exit` ends the whole process from code other than the program's entry point",
        ))
    }
}

impl Default for ProcessExitInLibrary {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ProcessExitInLibrary {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Exit", "FailFast"]) {
            if !call.receiver_is(&["Environment", "System.Environment"]) {
                continue;
            }
            if enclosing_body(call.node).and_then(name).is_some_and(|n| n == b"Main")
                || cx.path().ends_with("Program.cs")
            {
                continue;
            }
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(call.node, format!("`Environment.{name}` ends the whole process here")).emit();
        }
    }
}
