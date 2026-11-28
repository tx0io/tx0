use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::NEW_EXPR;

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// A database with `publiclyAccessible: true`, or an instance with a public IP address,
/// can be reached from anywhere the security groups allow. Keeping them in private subnets
/// behind a load balancer or bastion removes that exposure.
///
/// Reported are `publiclyAccessible: true` and `associatePublicIpAddress: true` in the
/// properties of constructs, in files that use the CDK.
pub(crate) struct PubliclyAccessibleResource(RuleInfo);

impl PubliclyAccessibleResource {
    pub(crate) fn new() -> Self {
        Self(info(
            "publicly-accessible-resource",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "a database or instance is given a public address that the internet can reach",
        ))
    }
}

impl Default for PubliclyAccessibleResource {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PubliclyAccessibleResource {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws-cdk") || !cx.text().contains("ublic") {
            return;
        }
        for construct in cx.nodes_of(NEW_EXPR) {
            let Some(props) = calls::args(construct).get(2).copied() else { continue };
            for key in ["publiclyAccessible", "associatePublicIpAddress"] {
                if let Some(value) =
                    calls::property(props, key).filter(|v| constant(*v) == Some(Constant::Bool(true)))
                {
                    cx.report(value, format!("`{key}` makes this resource reachable from the internet"))
                        .emit();
                }
            }
        }
    }
}
