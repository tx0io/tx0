use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, NEW_EXPR, OBJECT_EXPR};

use super::{calls, info};
use crate::syntax::string_constant;

/// A resource policy whose principal is `AnyPrincipal`, `StarPrincipal` or `"*"` allows
/// every AWS account and anonymous caller to perform its actions, unless conditions narrow
/// it.
///
/// Reported are `PolicyStatement` constructs whose `principals` include `new AnyPrincipal()`,
/// `new StarPrincipal()` or `new ArnPrincipal("*")`, without `conditions` and whose effect
/// is not `Deny`, in files that use the CDK.
pub(crate) struct PolicyPublicPrincipal(RuleInfo);

impl PolicyPublicPrincipal {
    pub(crate) fn new() -> Self {
        Self(info(
            "policy-public-principal",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "a resource policy grants access to any principal, that is, to everyone",
        ))
    }
}

impl Default for PolicyPublicPrincipal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PolicyPublicPrincipal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws-cdk") || !cx.text().contains("Principal") {
            return;
        }
        for construct in cx.nodes_of(NEW_EXPR) {
            if crate::syntax::callee_name(construct) != Some("PolicyStatement") {
                continue;
            }
            let Some(props) = calls::args(construct).first().copied().filter(|p| p.kind() == OBJECT_EXPR)
            else {
                continue;
            };
            let deny = calls::property(props, "effect")
                .is_some_and(|e| e.last_token().is_some_and(|t| t.text() == b"DENY"));
            if deny || calls::property(props, "conditions").is_some() {
                continue;
            }
            let public = calls::property(props, "principals").is_some_and(|v| {
                v.kind() == ARRAY_EXPR
                    && v.children().any(|p| {
                        p.kind() == NEW_EXPR
                            && match crate::syntax::callee_name(p) {
                                Some("AnyPrincipal" | "StarPrincipal") => true,
                                Some("ArnPrincipal") => {
                                    calls::args(p).first().and_then(|a| string_constant(*a)).as_deref()
                                        == Some("*")
                                }
                                _ => false,
                            }
                    })
            });
            if public {
                cx.report(construct, "this statement grants access to everyone").emit();
            }
        }
    }
}
