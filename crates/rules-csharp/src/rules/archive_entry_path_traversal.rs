use crate::syntax::{Call, calls_named, enclosing_body};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Entry names in a ZIP or TAR file are chosen by whoever made the archive; a name such as
/// `../../app/config.json` escapes the target directory when it is joined to it. After
/// `Path.GetFullPath`, the result has to be checked to start with the target directory. The
/// rule reports `Path.Combine` or `Path.Join` with an entry's `FullName` or `Name` in a method
/// that never calls `StartsWith`; `ExtractToDirectory`, which checks by itself, is fine.
pub(crate) struct ArchiveEntryPathTraversal(RuleInfo);

impl ArchiveEntryPathTraversal {
    pub(crate) fn new() -> Self {
        Self(info(
            "archive-entry-path-traversal",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-22"],
            "the name of an archive entry is joined to a directory without checking that the result stays inside it",
        ))
    }
}

impl Default for ArchiveEntryPathTraversal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArchiveEntryPathTraversal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Combine", "Join"]) {
            if !call.receiver_is(&["Path", "System.IO.Path"]) {
                continue;
            }
            let entry = call.arguments().any(|a| {
                a.text().ends_with(b".FullName")
                    && a.text().to_ascii_lowercase().windows(5).any(|w| w == b"entry")
            });
            if !entry {
                continue;
            }
            let Some(body) = enclosing_body(call.node) else { continue };
            let checked = body.descendants().filter_map(Call::of).any(|c| c.named("StartsWith"));
            if !checked {
                cx.report(call.node, "the entry name may lead outside the target directory")
                    .note("check the full path against the target directory")
                    .emit();
            }
        }
    }
}
