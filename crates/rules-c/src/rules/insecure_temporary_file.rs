use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `tmpnam`, `tempnam` and `mktemp` return a name that does not exist yet, and the file is
/// created in a second step; in between another process can create the file or a link of
/// that name and have the program write where it chooses. `mkstemp` and `tmpfile` create
/// the file in one step.
pub(crate) struct InsecureTemporaryFile(RuleInfo);

impl InsecureTemporaryFile {
    pub(crate) fn new() -> Self {
        Self(info(
            "insecure-temporary-file",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-377"],
            "a temporary file name is made with a function that leaves time for another process to take the name",
        ))
    }
}

impl Default for InsecureTemporaryFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InsecureTemporaryFile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["tmpnam", "tmpnam_r", "tempnam", "mktemp"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"tmpnam", b"tmpnam_r", b"tempnam", b"mktemp"]) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(
                call.callee,
                format!("`{name}` makes a name that another process can take before the file exists"),
            )
            .note("use `mkstemp` or `tmpfile`, which create the file at once")
            .emit();
        }
    }
}
