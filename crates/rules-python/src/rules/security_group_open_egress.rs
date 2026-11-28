use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{calls_named, is_true, keyword};

use super::info;

/// `allow_all_outbound=True` permits connections to any address and port. Narrow egress rules
/// make data exfiltration and command-and-control traffic harder.
pub(crate) struct SecurityGroupOpenEgress(RuleInfo);

impl SecurityGroupOpenEgress {
    pub(crate) fn new() -> Self {
        Self(info(
            "security-group-open-egress",
            Tier::Strict,
            Level::Note,
            &["security"],
            "an AWS CDK security group allows all outbound traffic, which lets a compromised instance reach anything",
        ))
    }
}

impl Default for SecurityGroupOpenEgress {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SecurityGroupOpenEgress {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("allow_all_outbound") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["aws_cdk.aws_ec2.SecurityGroup"]) {
            if let Some(value) = keyword(call, b"allow_all_outbound").filter(|v| is_true(*v)) {
                cx.report(value, "this security group allows every outbound connection").emit();
            }
        }
    }
}
