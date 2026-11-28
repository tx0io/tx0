use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, STRING_LIT};
use tx0_rule::{Context, Rule};

use crate::api::keyword;
use crate::syntax::{string_value, unparen};

use super::info;

/// Long-term AWS keys in source code end up in repositories, logs and packages, where they
/// are found and abused within minutes of a leak. Roles, instance profiles or the credential
/// chain provide credentials without them. Checked are literals shaped like access key IDs,
/// and literals given as `aws_secret_access_key`.
pub(crate) struct HardcodedAwsKey(RuleInfo);

impl HardcodedAwsKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-aws-key",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "an AWS access key ID or secret access key is written in the source",
        ))
    }
}

impl Default for HardcodedAwsKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedAwsKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("AKIA") && !text.contains("ASIA") && !text.contains("aws_secret_access_key") {
            return;
        }
        for literal in cx.nodes_of(STRING_LIT) {
            let Some(value) = string_value(literal) else { continue };
            if access_key_id(&value.value) {
                cx.report(literal, "an AWS access key ID is written in the source").emit();
            }
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(secret) =
                keyword(call, b"aws_secret_access_key").map(unparen).filter(|s| s.kind() == STRING_LIT)
            else {
                continue;
            };
            if string_value(secret).is_some_and(|v| v.value.len() >= 20) {
                cx.report(secret, "an AWS secret access key is written in the source").emit();
            }
        }
    }
}

/// Whether a value has the shape of an AWS access key ID: `AKIA` or `ASIA` and sixteen
/// upper-case letters or digits.
fn access_key_id(value: &[u8]) -> bool {
    value.len() == 20
        && (value.starts_with(b"AKIA") || value.starts_with(b"ASIA"))
        && value[4..].iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && !value[4..].iter().all(|b| *b == value[4])
}
