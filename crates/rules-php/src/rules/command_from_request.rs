use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{METHOD_CALL, NAMED_ARG, SHELL_EXEC, SPREAD_ARG, STATIC_CALL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{info, report_input};
use crate::syntax::{call_args, calls, method_name, plain_name};

/// `system("convert " . $_GET['file'])`: a shell command built from what the request sent
/// lets the sender run commands of their own. `system`, `exec`, `shell_exec`, `passthru`,
/// `popen`, `proc_open`, `pcntl_exec`, backticks, and a command given as one string to
/// Laravel's `Process` facade (`Process::run(...)`, `Process::path(...)->run(...)`) or to
/// `Process::fromShellCommandline` are checked; `escapeshellarg` around the value, a
/// command given as an array of arguments, or a fixed list of allowed values prevents it.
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

/// Whether a chain of calls starts at the `Process` class, `Process::run(...)` or
/// `Process::timeout(60)->run(...)`.
fn on_process(call: SyntaxNode<'_>) -> bool {
    let mut current = call;
    loop {
        match current.kind() {
            METHOD_CALL => match current.first_child() {
                Some(receiver) => current = receiver,
                None => return false,
            },
            STATIC_CALL => {
                return current
                    .first_child()
                    .and_then(plain_name)
                    .is_some_and(|n| n == "process" || n.ends_with("\\process"));
            }
            _ => return false,
        }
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
        if cx.text_has("Process") {
            let methods: Vec<_> =
                [METHOD_CALL, STATIC_CALL].into_iter().flat_map(|k| cx.nodes_of(k)).collect();
            for call in methods {
                let runs = method_name(call).is_some_and(|m| {
                    matches!(m.as_str(), "run" | "start" | "command" | "fromshellcommandline")
                });
                if runs && on_process(call) {
                    let arg = call_args(call).next().filter(|a| !matches!(a.kind(), NAMED_ARG | SPREAD_ARG));
                    if let Some(arg) = arg {
                        report_input(
                            cx,
                            call,
                            arg,
                            "the shell command",
                            "pass the command as an array of arguments",
                        );
                    }
                }
            }
        }
        for exec in cx.nodes_of(SHELL_EXEC).collect::<Vec<_>>() {
            report_input(cx, exec, exec, "the shell command", "pass each value through `escapeshellarg`");
        }
    }
}
