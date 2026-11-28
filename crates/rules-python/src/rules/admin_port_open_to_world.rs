use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, INT, LITERAL};
use tx0_rule::{Context, Rule};

use crate::api::{Args, callee_last, imports_from, method_call};
use crate::syntax::string_value;

use super::info;

/// Opening port 22, 3389 or a database administration port to `0.0.0.0/0` or `::/0` exposes it
/// to scans and password guessing from the whole internet. Access goes through a bastion, a
/// VPN or a list of known addresses.
pub(crate) struct AdminPortOpenToWorld(RuleInfo);

impl AdminPortOpenToWorld {
    pub(crate) fn new() -> Self {
        Self(info(
            "admin-port-open-to-world",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-284"],
            "an AWS CDK security group lets any address reach SSH, RDP or another administration port",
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
        if !cx.text().contains("ingress") || !imports_from(cx, "aws_cdk") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(method_call(call), Some((_, b"add_ingress_rule"))) {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            let (Some(peer), Some(port)) = (args.get(0, "peer"), args.get(1, "connection")) else { continue };
            let any = peer.kind() == CALL_EXPR
                && (matches!(callee_last(peer), Some(b"any_ipv4" | b"any_ipv6"))
                    || callee_last(peer) == Some(b"ipv4")
                        && Args::of(peer)
                            .and_then(|a| a.positional.first().copied())
                            .and_then(string_value)
                            .is_some_and(|v| v.value == b"0.0.0.0/0"));
            let admin = port.kind() == CALL_EXPR
                && callee_last(port) == Some(b"tcp")
                && Args::of(port).and_then(|a| a.positional.first().copied()).is_some_and(|p| {
                    p.kind() == LITERAL
                        && p.first_token().is_some_and(|t| t.kind() == INT)
                        && matches!(
                            p.text(),
                            b"22" | b"3389" | b"5432" | b"3306" | b"1433" | b"27017" | b"6379" | b"9200"
                        )
                });
            if any && admin {
                cx.report(call, "an administration port is open to every address").emit();
            }
        }
    }
}
