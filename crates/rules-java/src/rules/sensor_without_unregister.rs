use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::scope::Scopes;

/// A registered sensor listener keeps the sensor powered until it is unregistered, even
/// while the app is in the background. Code that registers in `onResume` usually
/// unregisters in `onPause`.
///
/// Reported is `registerListener` on a variable declared as `SensorManager` in a file
/// without any call of `unregisterListener`.
pub(crate) struct SensorWithoutUnregister(RuleInfo);

impl SensorWithoutUnregister {
    pub(crate) fn new() -> Self {
        Self(info(
            "sensor-without-unregister",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "an Android sensor listener is registered in a file that never unregisters one, so the sensor keeps running",
        ))
    }
}

impl Default for SensorWithoutUnregister {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SensorWithoutUnregister {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !calls_named(cx, &["unregisterListener"]).is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["registerListener"]) {
            let declared = call
                .receiver
                .and_then(|r| scopes.variable_of(r))
                .and_then(|v| v.ty)
                .and_then(crate::decl::simple_name);
            if declared == Some(b"SensorManager") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this sensor listener is never unregistered").emit();
        }
    }
}
