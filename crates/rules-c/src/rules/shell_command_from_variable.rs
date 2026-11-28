use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::literal_string;

/// `system(cmd)` and `popen(cmd, "r")` hand the string to the shell, which interprets
/// spaces, quotes, `;` and `$(...)`; if any part of it comes from input, the input can run
/// commands of its own. `execv` with an argument vector avoids the shell.
///
/// A literal command, and `system(NULL)`, which only asks whether there is a shell, are
/// left alone.
pub(crate) struct ShellCommandFromVariable(RuleInfo);

impl ShellCommandFromVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "shell-command-from-variable",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-78"],
            "a shell command is run from a string that is not a literal",
        ))
    }
}

impl Default for ShellCommandFromVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShellCommandFromVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["system", "popen"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"system", b"popen"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some(command) = args.first().copied() else { continue };
            let null = command.text() == b"NULL" || crate::facts::constant(command) == Some(0);
            if literal_string(command).is_some() || null || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(command, format!("`{name}` runs a command built at run time through the shell"))
                .note("quotes, `;` and `$(...)` in the string run commands of their own; use `execv` with separate arguments")
                .emit();
        }
    }
}
