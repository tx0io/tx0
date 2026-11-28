use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::scope::Scopes;

/// `LocationManager.requestLocationUpdates` keeps the GPS or network provider on as asked.
/// The fused location provider of Google Play services combines the sources and saves
/// battery for the same accuracy.
///
/// Reported is `requestLocationUpdates` on a variable declared as `LocationManager`.
pub(crate) struct RawLocationUpdates(RuleInfo);

impl RawLocationUpdates {
    pub(crate) fn new() -> Self {
        Self(info(
            "raw-location-updates",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "location updates are requested from the `LocationManager` directly, which keeps the chosen provider running where a fused provider would pick a cheaper one",
        ))
    }
}

impl Default for RawLocationUpdates {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RawLocationUpdates {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["requestLocationUpdates"]) {
            let declared = call
                .receiver
                .and_then(|r| scopes.variable_of(r))
                .and_then(|v| v.ty)
                .and_then(crate::decl::simple_name);
            if declared == Some(b"LocationManager") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "a fused location provider would save battery here").emit();
        }
    }
}
