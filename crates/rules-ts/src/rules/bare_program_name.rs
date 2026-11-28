use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{arguments, callee_name, string_constant};

/// `exec("git status")` runs the first `git` found on the `PATH` of the process. If an
/// attacker can put a file earlier on that path, or the working directory is on it, their
/// program runs instead. An absolute path pins the program.
///
/// Reported are `exec`, `execSync`, `execFile`, `execFileSync`, `spawn` and `spawnSync`
/// calls in files that use `child_process`, whose first argument is a string literal whose
/// first word is a name without a path.
pub(crate) struct BareProgramName(RuleInfo);

impl BareProgramName {
    pub(crate) fn new() -> Self {
        Self(info(
            "bare-program-name",
            Tier::Strict,
            Level::Warning,
            &["security"],
            "a program is started by its bare name, so whichever file of that name comes first on `PATH` runs",
        ))
    }
}

impl Default for BareProgramName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BareProgramName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("child_process") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = callee_name(call) else { continue };
            if !matches!(name, "exec" | "execSync" | "execFile" | "execFileSync" | "spawn" | "spawnSync") {
                continue;
            }
            let Some(command) = arguments(call).first().and_then(|a| string_constant(*a)) else { continue };
            let Some(program) = command.split_whitespace().next() else { continue };
            if !program.contains('/')
                && !program.contains('\\')
                && program.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
            {
                cx.report(
                    call,
                    format!("`{program}` is looked up on `PATH`, which another program can shadow"),
                )
                .emit();
            }
        }
    }
}
