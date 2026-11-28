use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// With `xfwd: true`, `http-proxy` and `http-proxy-middleware` add `X-Forwarded-For` and
/// related headers with the address of the client. When the target is a third party, that
/// discloses the users' addresses to it.
///
/// Reported are `createProxyMiddleware`, `createProxyServer` and `createProxy` calls with
/// `xfwd: true`.
pub(crate) struct ProxyForwardsClientIp(RuleInfo);

impl ProxyForwardsClientIp {
    pub(crate) fn new() -> Self {
        Self(info(
            "proxy-forwards-client-ip",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "a proxy is configured to forward the client's IP address to the server behind it",
        ))
    }
}

impl Default for ProxyForwardsClientIp {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ProxyForwardsClientIp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("xfwd") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(
                crate::syntax::callee_name(call),
                Some("createProxyMiddleware" | "createProxyServer" | "createProxy")
            ) {
                continue;
            }
            if calls::args(call).iter().any(|a| {
                calls::property(*a, "xfwd").is_some_and(|v| constant(v) == Some(Constant::Bool(true)))
            }) {
                cx.report(call, "this proxy forwards the client's IP address").emit();
            }
        }
    }
}
