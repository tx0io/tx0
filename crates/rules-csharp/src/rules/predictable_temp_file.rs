use crate::syntax::calls_named;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Path.GetTempFileName` creates a file with a sequential name in the shared temporary
/// directory, readable by other users on some systems, and fails once 65,535 such files
/// exist. A file opened with `FileMode.CreateNew` under a random name, in a directory only
/// the program can write, avoids both.
pub(crate) struct PredictableTempFile(RuleInfo);

impl PredictableTempFile {
    pub(crate) fn new() -> Self {
        Self(info(
            "predictable-temp-file",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-377"],
            "a temporary file is created with `Path.GetTempFileName`, in a shared directory under a guessable name",
        ))
    }
}

impl Default for PredictableTempFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PredictableTempFile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["GetTempFileName"]) {
            if call.receiver_is(&["Path", "System.IO.Path"]) {
                cx.report(
                    call.node,
                    "`Path.GetTempFileName` creates a predictable file in a shared directory",
                )
                .emit();
            }
        }
    }
}
