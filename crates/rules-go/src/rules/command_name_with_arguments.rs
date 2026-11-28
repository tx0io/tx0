use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `exec.Command("git status")`: the first argument is the name of the program, not a
/// command line, and no shell splits it, so Go looks for a program called `git status`
/// and fails. The arguments are passed separately, as `exec.Command("git", "status")`.
///
/// Reported is a constant program name for `exec.Command` or `exec.CommandContext` that
/// contains a space and no path separator, since a path to a program may contain spaces.
pub(crate) struct CommandNameWithArguments(RuleInfo);

impl CommandNameWithArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "command-name-with-arguments",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the name of a program to run contains its arguments, so no such program is found",
        ))
    }
}

impl Default for CommandNameWithArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommandNameWithArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"os/exec") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let at = match called(&scopes, call) {
                Some((b"os/exec", b"Command")) => 0,
                Some((b"os/exec", b"CommandContext")) => 1,
                _ => continue,
            };
            let Some(&name) = arguments(call).get(at) else { continue };
            let Some(value) = scopes.constant_string(name) else { continue };
            let trimmed = value.trim_ascii();
            if !trimmed.contains(&b' ') || value.contains(&b'/') || value.contains(&b'\\') {
                continue;
            }
            cx.report(name, "the program name contains a space; its arguments are not split off")
                .note("pass each argument separately")
                .emit();
        }
    }
}
