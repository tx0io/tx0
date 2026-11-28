use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `system("rm -rf /tmp/cache")`: the shell interprets the string, so the result
/// depends on the environment, `PATH` included, and any part of the command that comes
/// from outside can run other commands. `posix_spawn` or `fork` and `execv` run a program
/// with arguments directly.
pub(crate) struct ShellCommandCall(RuleInfo);

impl ShellCommandCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "shell-command-call",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-78"],
            "a command is run through the shell with `system` or `popen`",
        ))
    }
}

impl Default for ShellCommandCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShellCommandCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"system", b"popen"]) {
            if !library_function(&scopes, call.name())
                || call.arguments().is_none_or(|a| a.is_empty())
                || !as_written(&scopes, call.node)
            {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.callee, format!("`{name}` runs a command through the shell")).emit();
        }
    }
}
