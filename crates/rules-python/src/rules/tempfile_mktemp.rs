use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::calls_named;

/// `tempfile.mktemp()` returns a name that no file has yet, but another process can
/// create a file or a link of that name before this one opens it (CWE-377). The module's
/// documentation has deprecated it since Python 2.3. `tempfile.mkstemp`,
/// `NamedTemporaryFile` and `mkdtemp` create the file or directory at once.
pub(crate) struct TempfileMktemp(RuleInfo);

impl TempfileMktemp {
    pub(crate) fn new() -> Self {
        Self(info(
            "tempfile-mktemp",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-377"],
            "`tempfile.mktemp` returns a name another process can take first",
        ))
    }
}

impl Default for TempfileMktemp {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TempfileMktemp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["tempfile.mktemp"]) {
            cx.report(
                call,
                "`tempfile.mktemp` returns a name that another process can take before it is used",
            )
            .note("use `tempfile.mkstemp`, `NamedTemporaryFile` or `mkdtemp`, which create the file at once")
            .emit();
        }
    }
}
