use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `webView.addJavascriptInterface(bridge, "app")` lets every script in the view call the
/// methods of `bridge` marked `@JavascriptInterface`. If the view ever shows content the app
/// does not control, that content calls into the app. Review what the bridge allows and where
/// the view loads from.
pub(crate) struct JavascriptInterface(RuleInfo);

impl JavascriptInterface {
    pub(crate) fn new() -> Self {
        Self(info(
            "webview-javascript-interface",
            Tier::Strict,
            Level::Warning,
            &["security", "android", "cwe-749"],
            "an object is exposed to the scripts of a `WebView`",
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

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["addJavascriptInterface"]) {
            if call.arg_count() != 2 {
                continue;
            }
            cx.report(call.callee, "an object is exposed to every script the view runs").emit();
        }
    }
}
