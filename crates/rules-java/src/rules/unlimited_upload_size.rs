use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;

/// A limit of -1 accepts uploads of any size. A single large or slow request then ties up
/// memory, disk and a thread; a limit sized for the application refuses it early.
///
/// Reported is `setMaxUploadSize`, `setMaxUploadSizePerFile`, `setMaxFileSize`,
/// `setMaxRequestSize` or `setMaxInMemorySize` called with -1.
pub(crate) struct UnlimitedUploadSize(RuleInfo);

impl UnlimitedUploadSize {
    pub(crate) fn new() -> Self {
        Self(info(
            "unlimited-upload-size",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-770"],
            "the size of uploaded files or request bodies is left unlimited, so one request can fill memory or disk",
        ))
    }
}

impl Default for UnlimitedUploadSize {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnlimitedUploadSize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(
            cx,
            &[
                "setMaxUploadSize",
                "setMaxUploadSizePerFile",
                "setMaxFileSize",
                "setMaxRequestSize",
                "setMaxInMemorySize",
            ],
        ) {
            if call.arg_count() == 1 && call.arguments().next().and_then(super::facts::int_value) == Some(-1)
            {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "uploads of any size are accepted").emit();
        }
    }
}
