use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::request::{Arg, sinks};

/// `os.Setenv("LANG", r.Header.Get("Accept-Language"))`: the environment configures the
/// process and every program it starts, so a variable set from a request can change their
/// behaviour, as `LD_PRELOAD`, `PATH` or `GIT_SSH_COMMAND` do, and stays set for all later
/// requests.
///
/// The name or value given to `os.Setenv` must be a request value of the handler, as
/// described for the request values of the pack, that the function does not check in a
/// condition.
pub(crate) struct RequestValueInEnvironment(RuleInfo);

impl RequestValueInEnvironment {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-value-in-environment",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-15"],
            "an environment variable of the process is set from an HTTP request",
        ))
    }
}

impl Default for RequestValueInEnvironment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RequestValueInEnvironment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (arg, _) in sinks(cx, &[(b"os", b"Setenv", Arg::From(0))]) {
            cx.report(arg, "the environment of the process is set from the request")
                .note("the variable affects the whole process and the programs it starts, for every later request")
                .emit();
        }
    }
}
