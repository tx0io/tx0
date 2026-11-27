use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::request::{Arg, sinks};

/// `exec.Command("convert", r.FormValue("file"), "out.png")`: without a shell there is no
/// injection of whole commands, but a value from the request still chooses the program, or
/// passes options: `--output=/etc/...` or `-exec` change what a tool does. Values are
/// checked, and separated from options with `--` where the tool supports it.
///
/// The program or an argument of `exec.Command` or `exec.CommandContext` must be a request
/// value of the handler, as described for the request values of the pack, that the
/// function does not check in a condition.
pub(crate) struct RequestValueInCommand(RuleInfo);

impl RequestValueInCommand {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-value-in-command",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-88"],
            "a program is run with a name or argument taken from an HTTP request without a check",
        ))
    }
}

impl Default for RequestValueInCommand {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: [(&[u8], &[u8], Arg); 2] =
    [(b"os/exec", b"Command", Arg::From(0)), (b"os/exec", b"CommandContext", Arg::From(1))];

impl Rule for RequestValueInCommand {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (arg, function) in sinks(cx, &FUNCTIONS) {
            cx.report(arg, format!("`{function}` is given a value taken from the request"))
                .note("check the value, and end the options with `--` if the program supports it")
                .emit();
        }
    }
}
