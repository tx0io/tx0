use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::calls_named;

/// `breakpoint()`, `pdb.set_trace()`: a call that stops the program in a debugger was
/// left in the code. Where no one is at the terminal, the program hangs; where someone
/// is, they get a prompt that runs any code (CWE-489).
pub(crate) struct DebuggerCall(RuleInfo);

impl DebuggerCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "debugger-call",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-489"],
            "a call stops the program in a debugger",
        ))
    }
}

impl Default for DebuggerCall {
    fn default() -> Self {
        Self::new()
    }
}

const DEBUGGERS: &[&str] = &[
    "breakpoint",
    "pdb.set_trace",
    "pdb.post_mortem",
    "ipdb.set_trace",
    "ipdb.post_mortem",
    "pudb.set_trace",
    "IPython.embed",
    "IPython.terminal.embed.embed",
    "pydevd.settrace",
    "debugpy.breakpoint",
];

impl Rule for DebuggerCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, DEBUGGERS) {
            cx.report(call, format!("`{name}` stops the program in a debugger"))
                .note("remove it before the code is shipped")
                .emit();
        }
    }
}
