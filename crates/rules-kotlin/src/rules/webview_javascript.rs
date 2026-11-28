use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `settings.javaScriptEnabled = true` lets every page the view loads run scripts in the app,
/// which combined with loading untrusted content or a JavaScript interface opens it to script
/// injection. Enable it only for content the app controls.
pub(crate) struct WebviewJavascript(RuleInfo);

impl WebviewJavascript {
    pub(crate) fn new() -> Self {
        Self(info(
            "webview-javascript-enabled",
            Tier::Strict,
            Level::Warning,
            &["security", "android", "cwe-79"],
            "JavaScript is enabled in a `WebView`, which runs scripts of every page it loads",
        ))
    }
}

impl Default for WebviewJavascript {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WebviewJavascript {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(ASSIGNMENT) {
            let Some((target, value)) = operands(node) else { continue };
            if target.kind() == DOT_EXPR
                && target.last_token().is_some_and(|t| t.text() == b"javaScriptEnabled")
                && is_literal(value, &[TRUE_KW])
            {
                cx.report(node, "JavaScript is enabled for every page this view loads").emit();
            }
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() == Some("setJavaScriptEnabled")
                && call.args().first().is_some_and(|a| is_literal(*a, &[TRUE_KW]))
            {
                cx.report(node, "JavaScript is enabled for every page this view loads").emit();
            }
        }
    }
}
