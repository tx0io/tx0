use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::FIELD_ACCESS;

use super::support::calls_named;
use super::test_code::imports_from;

/// The IMEI, serial number, MAC address and the Android ID identify a device for good.
/// Stored or sent, they let anyone link activity across apps and after a reset. An ID the
/// app generates itself identifies the installation without that reach.
///
/// Reported, in files that import `android`, is `getDeviceId`, `getImei`, `getMeid`,
/// `getSubscriberId`, `getSimSerialNumber`, `getSerial`, `getMacAddress` and
/// `Settings.Secure.ANDROID_ID`.
pub(crate) struct PersistentDeviceIdentifier(RuleInfo);

impl PersistentDeviceIdentifier {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardware-identifier-read",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-359"],
            "an Android app reads a hardware identifier that survives reinstalls, which tracks the device across apps and owners",
        ))
    }
}

impl Default for PersistentDeviceIdentifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PersistentDeviceIdentifier {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "android.") {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(
            cx,
            &[
                "getDeviceId",
                "getImei",
                "getMeid",
                "getSubscriberId",
                "getSimSerialNumber",
                "getSerial",
                "getMacAddress",
            ],
        ) {
            if call.arg_count() <= 1 && call.receiver.is_some() {
                found.push(node);
            }
        }
        for access in cx.nodes_of(FIELD_ACCESS) {
            if access.text().ends_with(b"Secure.ANDROID_ID") {
                found.push(access);
            }
        }
        found.sort_by_key(|n| n.id());
        for node in found {
            cx.report(node, "this identifier tracks the device beyond the app").emit();
        }
    }
}
