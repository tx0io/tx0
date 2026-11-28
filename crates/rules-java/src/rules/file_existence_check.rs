use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;

/// A test of whether a file exists is out of date as soon as it returns: another process
/// can create or delete the file before the next line runs. The tests are also slow on some
/// file systems. Opening or creating the file and handling the exception answers the same
/// question at the moment that matters.
pub(crate) struct FileExistenceCheck(RuleInfo);

impl FileExistenceCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "file-existence-check",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a path is tested with `Files.exists`, `notExists`, `isDirectory` or `isRegularFile`, which answer for a moment that may have passed when the file is used",
        ))
    }
}

impl Default for FileExistenceCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FileExistenceCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["exists", "notExists", "isDirectory", "isRegularFile"]) {
            if call.receiver.is_some_and(|r| r.kind() == tx0_java::kind::NAME_REF && r.text() == b"Files") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this test of a path may be out of date when the path is used").emit();
        }
    }
}
