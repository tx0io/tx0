use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{imports_from, is_true, keyword};

use super::info;

/// `publicly_accessible=True` on a database and `associate_public_ip_address=True` on an
/// instance give them addresses that the whole internet can try to reach. Private subnets
/// with access through a load balancer or bastion keep them out of view.
pub(crate) struct CdkPublicNetworkAccess(RuleInfo);

impl CdkPublicNetworkAccess {
    pub(crate) fn new() -> Self {
        Self(info(
            "cdk-public-network-access",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-284"],
            "an AWS CDK resource is made reachable from the internet with `publicly_accessible` or a public IP address",
        ))
    }
}

impl Default for CdkPublicNetworkAccess {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CdkPublicNetworkAccess {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("public") || !imports_from(cx, "aws_cdk") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            for name in [b"publicly_accessible".as_slice(), b"associate_public_ip_address"] {
                if let Some(value) = keyword(call, name).filter(|v| is_true(*v)) {
                    cx.report(value, "this makes the resource reachable from the internet").emit();
                }
            }
        }
    }
}
