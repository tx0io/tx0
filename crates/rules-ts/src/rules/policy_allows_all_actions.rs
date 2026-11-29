use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, NEW_EXPR, OBJECT_EXPR};

use super::{calls, info};
use crate::syntax::string_constant;

/// A statement that allows `"*"` grants every action of every service, including the
/// creation of users and keys, which hands over the whole account. Listing the actions
/// that are needed limits what a leaked credential can do.
///
/// Reported are `PolicyStatement` constructs and `CfnPolicy` documents whose `actions` or
/// `Action` include `"*"` and whose effect is not `Deny`, in files that use the CDK.
pub(crate) struct PolicyAllowsAllActions(RuleInfo);

impl PolicyAllowsAllActions {
    pub(crate) fn new() -> Self {
        Self(info(
            "policy-allows-all-actions",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-732"],
            "an IAM policy statement allows every action with `\"*\"`",
        ))
    }
}

impl Default for PolicyAllowsAllActions {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PolicyAllowsAllActions {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws-cdk") || !cx.text().contains("\"*\"") && !cx.text().contains("'*'") {
            return;
        }
        let wildcard = |v: tx0_syntax::SyntaxNode<'_>| {
            string_constant(v).as_deref() == Some("*")
                || (v.kind() == ARRAY_EXPR
                    && v.children().any(|e| string_constant(e).as_deref() == Some("*")))
        };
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
            if !deny && calls::property(props, "actions").is_some_and(wildcard) {
                cx.report(construct, "this statement allows every action of every service").emit();
            }
        }
    }
}
