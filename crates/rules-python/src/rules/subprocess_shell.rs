use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, Keyword, calls_named, keyword_constant};
use crate::fixed::{Sink, is_fixed};

/// `subprocess.run(command, shell=True)`: the command goes to the system shell, which
/// reads quotes, `;`, `|`, `$(...)` and more in it. When part of the command comes from
/// outside, it can run other commands (CWE-78). A list of arguments without a shell
/// passes each value as it is.
///
/// Reported are the functions of `subprocess` with `shell=True`, and `getoutput` and
/// `getstatusoutput`, which always use the shell, when the command is not fixed: made of
/// literals, numbers and values quoted with `shlex.quote` alone.
pub(crate) struct SubprocessShell(RuleInfo);

impl SubprocessShell {
    pub(crate) fn new() -> Self {
        Self(info(
            "subprocess-shell",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-78"],
            "a command built at run time is run through the shell",
        ))
    }
}

impl Default for SubprocessShell {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: &[&str] = &[
    "subprocess.run",
    "subprocess.call",
    "subprocess.check_call",
    "subprocess.check_output",
    "subprocess.Popen",
    "subprocess.getoutput",
    "subprocess.getstatusoutput",
];

impl Rule for SubprocessShell {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let calls = calls_named(cx, &mut scopes, FUNCTIONS);
        let Some(scopes) = scopes.as_ref() else { return };
        for (call, name) in calls {
            let Some(args) = Args::of(call) else { continue };
            let always = name.ends_with("output") && name.contains(".get");
            let shell = args.keyword("shell").and_then(keyword_constant) == Some(Keyword::True);
            if !(always || shell) {
                continue;
            }
            let Some(command) = args.get(0, if always { "cmd" } else { "args" }) else { continue };
            if is_fixed(scopes, command, Sink::Shell) {
                continue;
            }
            cx.report(call, format!("`{name}` runs a command built at run time through the shell"))
                .note("pass a list of arguments without `shell=True`, or quote each value with `shlex.quote`")
                .emit();
        }
    }
}
