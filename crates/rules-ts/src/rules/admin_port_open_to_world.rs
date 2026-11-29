use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// Administration services such as SSH and RDP are scanned and attacked constantly. Open
/// to `0.0.0.0/0` or `::/0`, they are one weak password or unpatched flaw away from a
/// compromise. A bastion, a VPN or a list of known addresses narrows who can try.
///
/// Reported are `addIngressRule` calls whose peer is `Peer.anyIpv4()` or `Peer.anyIpv6()`
/// and whose port is TCP 22, 3389, 5900, 5985 or 5986, in files that use the CDK.
pub(crate) struct AdminPortOpenToWorld(RuleInfo);

impl AdminPortOpenToWorld {
    pub(crate) fn new() -> Self {
        Self(info(
            "admin-port-open-to-world",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-284"],
            "a security group lets the whole internet reach SSH, RDP or another administration port",
        ))
    }
}

impl Default for AdminPortOpenToWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AdminPortOpenToWorld {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws-cdk") || !cx.text().contains("addIngressRule") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if crate::syntax::callee_name(call) != Some("addIngressRule") {
                continue;
            }
            let args = calls::args(call);
            let (Some(peer), Some(port)) = (args.first(), args.get(1)) else { continue };
            let anywhere = peer.kind() == CALL_EXPR
                && matches!(crate::syntax::callee_name(*peer), Some("anyIpv4" | "anyIpv6"));
            let admin = port.kind() == CALL_EXPR && crate::syntax::callee_name(*port) == Some("tcp") && calls::args(*port).first().and_then(|a| constant(*a)).is_some_and(|c| matches!(c, Constant::Number(n) if [22.0, 3389.0, 5900.0, 5985.0, 5986.0].contains(&n)));
            if anywhere && admin {
                cx.report(call, "this opens an administration port to the whole internet").emit();
            }
        }
    }
}
