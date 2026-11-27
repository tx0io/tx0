use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `Environment.getExternalStorageDirectory()` and `getExternalStoragePublicDirectory(...)`
/// point to storage shared by all apps, so what the app writes there can be read and replaced
/// by others. The app's own directories keep files private. Both functions are deprecated.
pub(crate) struct ExternalStorage(RuleInfo);

impl ExternalStorage {
    pub(crate) fn new() -> Self {
        Self(info(
            "shared-external-storage",
            Tier::Strict,
            Level::Warning,
            &["security", "android", "cwe-922"],
            "files are put in shared external storage, where other apps can read them",
        ))
    }
}

impl Default for ExternalStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExternalStorage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(name, "getExternalStorageDirectory" | "getExternalStoragePublicDirectory") {
                continue;
            }
            if !call.receiver().is_some_and(|r| names(r, "Environment")) {
                continue;
            }
            cx.report(call.callee, format!("`{name}` is storage shared with every app"))
                .note("use the app's own directories")
                .emit();
        }
    }
}
