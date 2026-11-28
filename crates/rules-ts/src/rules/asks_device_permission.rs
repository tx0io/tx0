use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;

/// Location, camera, microphone and notifications are powerful permissions. Asking for
/// them, especially on load and not in reply to a user's action, is intrusive, gets denied
/// and, once granted, exposes sensitive data to every script of the page.
///
/// Reported are calls of `getCurrentPosition` and `watchPosition` on `navigator.geolocation`,
/// `getUserMedia` and `getDisplayMedia` on `navigator.mediaDevices`, and
/// `Notification.requestPermission`.
pub(crate) struct AsksDevicePermission(RuleInfo);

impl AsksDevicePermission {
    pub(crate) fn new() -> Self {
        Self(info(
            "asks-device-permission",
            Tier::Strict,
            Level::Warning,
            &["security"],
            "the page asks for the user's location, camera, microphone or permission to notify",
        ))
    }
}

impl Default for AsksDevicePermission {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsksDevicePermission {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("navigator") && !text.contains("Notification") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let what = match target.text() {
                b"navigator.geolocation.getCurrentPosition" | b"navigator.geolocation.watchPosition" => {
                    "the user's location"
                }
                b"navigator.mediaDevices.getUserMedia" => "the camera or microphone",
                b"navigator.mediaDevices.getDisplayMedia" => "the screen",
                b"Notification.requestPermission" => "permission to show notifications",
                _ => continue,
            };
            cx.report(call, format!("this asks for {what}")).emit();
        }
    }
}
