use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, string_value};

/// `Server` and `X-Powered-By` headers announce the software, and often its version, to
/// every client. They help nobody but those looking for a matching exploit.
///
/// Reported is `setHeader` or `addHeader` with `"Server"` or `"X-Powered-By"`.
pub(crate) struct VersionHeader(RuleInfo);

impl VersionHeader {
    pub(crate) fn new() -> Self {
        Self(info(
            "version-header",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-200"],
            "a response header names the server or framework, which tells attackers which known flaws to try",
        ))
    }
}

impl Default for VersionHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VersionHeader {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setHeader", "addHeader"]) {
            let name = call.arguments().next().and_then(string_value).map(|s| s.to_ascii_lowercase());
            if matches!(name.as_deref(), Some("server" | "x-powered-by")) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this header announces the server software").emit();
        }
    }
}
