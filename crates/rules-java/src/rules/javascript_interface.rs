use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;

/// `webView.addJavascriptInterface(bridge, "app")` lets every script of every page the
/// view loads call the public methods of `bridge`, including scripts injected into
/// untrusted content (CWE-749), as the Android documentation of the method warns.
///
/// Reported is a call of `addJavascriptInterface`.
pub(crate) struct JavascriptInterface(RuleInfo);

impl JavascriptInterface {
    pub(crate) fn new() -> Self {
        Self(info(
            "javascript-interface",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-749"],
            "a Java object is exposed to the scripts of a WebView",
        ))
    }
}

impl Default for JavascriptInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JavascriptInterface {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["addJavascriptInterface"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["addJavascriptInterface"]) {
            if call.arg_count() == 2 && call.receiver.is_some() {
                found.push((node, "every script this view loads can call the methods of this object"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
