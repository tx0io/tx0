use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `MIXED_CONTENT_ALWAYS_ALLOW` lets a secure page load scripts and other content over plain
/// HTTP, which an attacker on the network can replace. Android blocks mixed content by
/// default since API 21.
pub(crate) struct WebviewMixedContent(RuleInfo);

impl WebviewMixedContent {
    pub(crate) fn new() -> Self {
        Self(info(
            "webview-mixed-content",
            Tier::Default,
            Level::Warning,
            &["security", "android", "cwe-319"],
            "a `WebView` is allowed to load plain HTTP content into HTTPS pages",
        ))
    }
}

impl Default for WebviewMixedContent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WebviewMixedContent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(DOT_EXPR) {
            if node.last_token().is_none_or(|t| token_text(t) != "MIXED_CONTENT_ALWAYS_ALLOW") {
                continue;
            }
            cx.report(node, "the web view loads plain HTTP content into secure pages")
                .note("keep the default `MIXED_CONTENT_NEVER_ALLOW`")
                .emit();
        }
    }
}
