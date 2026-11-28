use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, NEW_EXPR, OBJECT_EXPR};

use super::{calls, info};
use crate::syntax::string_constant;

/// Granting an action on `"*"` lets the holder act on every resource of that kind in the
/// account, also those created later for other purposes. Naming the resources limits the
/// damage a leaked credential can do. Some read-only and listing actions only work on
/// `"*"`, which is why this rule is strict.
///
/// Reported are `PolicyStatement` constructs whose `resources` include `"*"` and whose
/// effect is not `Deny`, in files that use the CDK.
pub(crate) struct PolicyOnAllResources(RuleInfo);

impl PolicyOnAllResources {
    pub(crate) fn new() -> Self {
        Self(info(
            "policy-on-all-resources",
            Tier::Strict,
            Level::Warning,
            &["security"],
            "an IAM policy statement applies its actions to every resource with `\"*\"`",
        ))
    }
}

impl Default for PolicyOnAllResources {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PolicyOnAllResources {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws-cdk") {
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
            let all = calls::property(props, "resources").is_some_and(|v| {
                v.kind() == ARRAY_EXPR && v.children().any(|e| string_constant(e).as_deref() == Some("*"))
            });
            if !deny && all {
                cx.report(construct, "this statement applies to every resource").emit();
            }
        }
    }
}
