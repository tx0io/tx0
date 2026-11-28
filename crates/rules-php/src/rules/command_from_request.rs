use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::SHELL_EXEC;
use tx0_rule::{Context, Rule};

use super::{info, report_input};
use crate::syntax::calls;

/// `system("convert " . $_GET['file'])`: a shell command built from what the request sent
/// lets the sender run commands of their own. `system`, `exec`, `shell_exec`, `passthru`,
/// `popen`, `proc_open`, `pcntl_exec` and backticks are checked; `escapeshellarg` around
/// the value, or a fixed list of allowed values, prevents it.
pub(crate) struct CommandFromRequest(RuleInfo);

impl CommandFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "command-from-request",
            Tier::Default,
            Level::Error,
            &["security", "cwe-78"],
            "a shell command is built from request input",
        ))
    }
}

const RUN: [&str; 7] = ["system", "exec", "shell_exec", "passthru", "popen", "proc_open", "pcntl_exec"];

impl Rule for CommandFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let sinks: Vec<_> =
            calls(cx).filter(|c| RUN.contains(&c.name())).filter_map(|c| Some((c.node, c.arg(0)?))).collect();
        for (call, arg) in sinks {
            report_input(cx, call, arg, "the shell command", "pass each value through `escapeshellarg`");
        }
        for exec in cx.nodes_of(SHELL_EXEC).collect::<Vec<_>>() {
            report_input(cx, exec, exec, "the shell command", "pass each value through `escapeshellarg`");
        }
    }
}
