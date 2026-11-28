use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARROW_FUNCTION, BLOCK, FUNCTION_EXPR, PROPERTY};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// Node's TLS client calls `checkServerIdentity` to make sure the certificate was issued
/// for the host it connects to; it reports a mismatch by returning an error. A function
/// that returns nothing accepts a valid certificate for any other host, so an attacker
/// with a certificate for their own domain can stand in for the server.
///
/// Reported is the option `checkServerIdentity` given a function whose body is empty or
/// is `undefined`.
pub(crate) struct HostnameCheckDisabled(RuleInfo);

impl HostnameCheckDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "hostname-check-disabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-297"],
            "the hostname check of a TLS connection is replaced by one that accepts every host",
        ))
    }
}

impl Default for HostnameCheckDisabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HostnameCheckDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PROPERTY])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for property in cx.nodes_of(PROPERTY) {
            if calls::property_name(property).as_deref() != Some(b"checkServerIdentity") {
                continue;
            }
            let Some(value) = property.children().last().map(unparen) else { continue };
            if value.kind() != ARROW_FUNCTION && value.kind() != FUNCTION_EXPR {
                continue;
            }
            let Some(body) = value.children().last() else { continue };
            let accepts_all = if body.kind() == BLOCK {
                body.first_child().is_none()
            } else {
                scopes.global(body) == Some("undefined")
            };
            if accepts_all {
                cx.report(property, "this `checkServerIdentity` accepts a certificate for any host").emit();
            }
        }
    }
}
