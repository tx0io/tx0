use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule, replace};

use super::info;
use crate::syntax::*;

/// `WebView.setWebContentsDebuggingEnabled(true)` lets anyone with USB access inspect and
/// change the content of every web view in the app, including session data. It is meant for
/// debug builds, as in `setWebContentsDebuggingEnabled(BuildConfig.DEBUG)`. The fix writes
/// that; it is unsafe, as `BuildConfig` must be generated and imported in the module.
pub(crate) struct WebviewDebugging(RuleInfo);

impl WebviewDebugging {
    pub(crate) fn new() -> Self {
        Self(info(
            "webview-debugging-enabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "android", "cwe-489"],
            "remote debugging of web views is turned on unconditionally",
        ))
    }
}

impl Default for WebviewDebugging {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WebviewDebugging {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("setWebContentsDebuggingEnabled")
                || !call.args().first().is_some_and(|a| is_literal(*a, &[TRUE_KW]))
            {
                continue;
            }
            let Some(&arg) = call.args().first() else { continue };
            cx.report(node, "web view debugging is on in every build")
                .note("pass `BuildConfig.DEBUG` instead of `true`")
                .fix(
                    Applicability::Unsafe,
                    "pass `BuildConfig.DEBUG`",
                    vec![replace(arg, "BuildConfig.DEBUG")],
                )
                .emit();
        }
    }
}
