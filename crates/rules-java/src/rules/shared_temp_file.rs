use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, receiver_is};
use crate::scope::Scopes;

/// `File.createTempFile` creates its file with the default permissions of the process,
/// often readable by every user, in the shared temporary directory. Other users can then
/// read what is written there. `Files.createTempFile` creates the file readable only by its
/// owner on systems with POSIX permissions.
pub(crate) struct SharedTempFile(RuleInfo);

impl SharedTempFile {
    pub(crate) fn new() -> Self {
        Self(info(
            "shared-temp-file",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-377"],
            "a temporary file is created with the default permissions of the process",
        ))
    }
}

impl Default for SharedTempFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SharedTempFile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = calls_named(cx, &["createTempFile"])
            .into_iter()
            .filter(|(_, call)| receiver_is(&scopes, call, "File"))
            .map(|(node, _)| node)
            .collect();
        for node in found {
            cx.report(node, "`File.createTempFile` leaves the file with the default permissions")
                .note("`Files.createTempFile` makes it readable by its owner only")
                .emit();
        }
    }
}
