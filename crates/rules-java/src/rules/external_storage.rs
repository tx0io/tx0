use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;

/// On Android, external storage is shared: other apps with the storage permission, and
/// anyone who mounts the card, can read and change what is written there (CWE-922). Data
/// that is private to the app belongs in its internal storage, as the Android data storage
/// guide says.
///
/// Reported is a call of `getExternalStorageDirectory`, `getExternalStoragePublicDirectory`,
/// `getExternalFilesDir`, `getExternalFilesDirs` or `getExternalCacheDir`.
pub(crate) struct ExternalStorage(RuleInfo);

impl ExternalStorage {
    pub(crate) fn new() -> Self {
        Self(info(
            "external-storage",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-922"],
            "files are kept in the external storage of an Android device, which other apps can read",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        let names = [
            "getExternalStorageDirectory",
            "getExternalStoragePublicDirectory",
            "getExternalFilesDir",
            "getExternalFilesDirs",
            "getExternalCacheDir",
        ];
        for (node, _) in calls_named(cx, &names) {
            found.push((node, "external storage can be read and changed by other apps"));
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
