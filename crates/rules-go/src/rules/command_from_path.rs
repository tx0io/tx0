use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `exec.Command("git", "status")`: a program named without a directory is looked up in
/// the directories of `PATH`, so whoever controls `PATH`, or can write to one of its
/// directories, decides which program runs. Services that run with more privileges than
/// their callers name programs by absolute path, or set `PATH` themselves.
///
/// Reported are calls of `Command`, `CommandContext` and `LookPath` of `os/exec`, resolved
/// through the imports, whose program is a constant string without a `/` or `\`. Most
/// programs rely on `PATH` deliberately, so the rule is strict.
pub(crate) struct CommandFromPath(RuleInfo);

impl CommandFromPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "command-from-path",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-426"],
            "a program is started by a bare name, so the directories of `PATH` decide which one runs",
        ))
    }
}

impl Default for CommandFromPath {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommandFromPath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["os/exec"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"os/exec") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let at = match called(&scopes, call) {
                Some((b"os/exec", b"Command" | b"LookPath")) => 0,
                Some((b"os/exec", b"CommandContext")) => 1,
                _ => continue,
            };
            let Some(program) = arguments(call).get(at).copied() else { continue };
            let Some(name) = scopes.constant_string(program) else { continue };
            if name.is_empty() || name.iter().any(|&b| b == b'/' || b == b'\\') {
                continue;
            }
            let name = String::from_utf8_lossy(&name).into_owned();
            cx.report(program, format!("`{name}` is looked up in the directories of `PATH`"))
                .note("name the program by its absolute path where `PATH` may not be trusted")
                .emit();
        }
    }
}
