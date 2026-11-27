use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::FIELD_ACCESS;

/// The gyroscope draws much more power than the accelerometer and the rotation-vector
/// sensors that already fuse it. Unless raw rotation rates are needed, the cheaper sensors
/// answer the same questions.
///
/// Reported is `Sensor.TYPE_GYROSCOPE` and `Sensor.TYPE_GYROSCOPE_UNCALIBRATED`.
pub(crate) struct GyroscopeSensor(RuleInfo);

impl GyroscopeSensor {
    pub(crate) fn new() -> Self {
        Self(info(
            "gyroscope-request",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "an Android app asks for the gyroscope, one of the most power-hungry motion sensors",
        ))
    }
}

impl Default for GyroscopeSensor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GyroscopeSensor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for access in cx.nodes_of(FIELD_ACCESS) {
            let text = access.text();
            if text == b"Sensor.TYPE_GYROSCOPE" || text == b"Sensor.TYPE_GYROSCOPE_UNCALIBRATED" {
                found.push(access);
            }
        }
        for access in found {
            cx.report(access, "the gyroscope costs more power than the fused motion sensors").emit();
        }
    }
}
