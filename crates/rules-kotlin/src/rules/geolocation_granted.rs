use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `onGeolocationPermissionsShowPrompt` asks whether a page may read the device location.
/// Answering `callback.invoke(origin, true, ...)` without looking at the origin hands the
/// location to any site the web view loads.
pub(crate) struct GeolocationGranted(RuleInfo);

impl GeolocationGranted {
    pub(crate) fn new() -> Self {
        Self(info(
            "geolocation-granted-to-every-origin",
            Tier::Recommended,
            Level::Warning,
            &["security", "android", "cwe-359"],
            "a `WebView` grants location access to every page that asks",
        ))
    }
}

impl Default for GeolocationGranted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GeolocationGranted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if name_of(decl) != Some("onGeolocationPermissionsShowPrompt") {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            if body.descendants().any(|n| matches!(n.kind(), IF_EXPR | WHEN_EXPR)) {
                continue;
            }
            for node in body.descendants() {
                let Some(call) = Call::of(node) else { continue };
                if call.name() == Some("invoke")
                    && call.args().get(1).is_some_and(|a| is_literal(*a, &[TRUE_KW]))
                {
                    cx.report(node, "every origin is given the device location")
                        .note("grant it only to origins you trust, or ask the user")
                        .emit();
                }
            }
        }
    }
}
