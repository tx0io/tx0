use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, METHOD_CALL, NEW_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::int_value;
use super::info;
use super::support::{calls_named, news_of};
use crate::decl::simple_name;

/// Commons `FileUpload` reads as many parts and as many bytes as a request sends unless it is
/// told otherwise: a request with a million tiny parts, or one huge file, takes the server's
/// memory, threads or disk (CWE-770; CVE-2023-24998 was this). `setFileCountMax`, and
/// `setSizeMax` or `setFileSizeMax`, put limits on it.
///
/// Reported is an upload object of Commons `FileUpload` (`ServletFileUpload`,
/// `JakartaServletFileUpload`, `DiskFileUpload`, `PortletFileUpload`) made in a file that
/// never calls `setFileCountMax`, and a call of `setSizeMax`, `setFileSizeMax` or
/// `setFileCountMax` with `-1`, which turns the limit off.
pub(crate) struct UploadWithoutLimits(RuleInfo);

impl UploadWithoutLimits {
    pub(crate) fn new() -> Self {
        Self(info(
            "upload-without-limits",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-770"],
            "a multipart upload is parsed without a limit on the number of parts or on their size",
        ))
    }
}

impl Default for UploadWithoutLimits {
    fn default() -> Self {
        Self::new()
    }
}

const UPLOADS: [&str; 4] =
    ["ServletFileUpload", "JakartaServletFileUpload", "DiskFileUpload", "PortletFileUpload"];

impl Rule for UploadWithoutLimits {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR, METHOD_CALL]).tokens(&[
            "FileUpload",
            "setSizeMax",
            "setFileSizeMax",
            "setFileCountMax",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("FileUpload") || cx.in_test_file() {
            return;
        }
        let mut found = Vec::new();
        if !cx.text_has("setFileCountMax") {
            for new in news_of(cx, &UPLOADS) {
                // An anonymous subclass may set its limits itself.
                if new.child(tx0_java::kind::CLASS_BODY).is_some() {
                    continue;
                }
                let named = new
                    .child(CLASS_TYPE)
                    .and_then(simple_name)
                    .is_some_and(|n| UPLOADS.iter().any(|u| n == u.as_bytes()));
                if named {
                    found.push((new, "this upload has no limit on the number of parts"));
                }
            }
        }
        for (node, call) in calls_named(cx, &["setSizeMax", "setFileSizeMax", "setFileCountMax"]) {
            if call.arg_count() == 1 && call.arguments().next().and_then(int_value) == Some(-1) {
                found.push((node, "`-1` turns this upload limit off"));
            }
        }
        for (node, message) in found {
            cx.report(node, message)
                .note(
                    "set limits with `setFileCountMax`, and `setSizeMax` or `setFileSizeMax`, before parsing",
                )
                .emit();
        }
    }
}
