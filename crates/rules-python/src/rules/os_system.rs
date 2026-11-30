use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, calls_named};
use crate::fixed::{Sink, is_fixed};

/// `os.system(command)`, `os.popen(command)`: both pass the command to the system shell.
/// When part of it comes from outside, quotes, `;` or `$(...)` in it can run other
/// commands (CWE-78). `subprocess.run` with a list of arguments runs a program without a
/// shell.
///
/// Calls whose command is fixed, made of literals, numbers and values quoted with
/// `shlex.quote` alone, are left alone.
pub(crate) struct OsSystem(RuleInfo);

impl OsSystem {
    pub(crate) fn new() -> Self {
        Self(info(
            "os-system",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-78"],
            "`os.system` or `os.popen` runs a command built at run time",
        ))
    }
}

impl Default for OsSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OsSystem {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let calls = calls_named(cx, &mut scopes, &["os.system", "os.popen"]);
        let Some(scopes) = scopes.as_ref() else { return };
        for (call, name) in calls {
            let Some(args) = Args::of(call) else { continue };
            let Some(command) = args.get(0, "cmd").or_else(|| args.keyword("command")) else { continue };
            if is_fixed(scopes, command, Sink::Shell) {
                continue;
            }
            cx.report(call, format!("`{name}` runs a command built at run time through the shell"))
                .note("use `subprocess.run` with a list of arguments")
                .emit();
        }
    }
}
