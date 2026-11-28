use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR};

use super::{calls, info};
use crate::syntax::string_constant;

/// A method with the authorization type `NONE` can be called by anyone who knows the URL.
/// Public endpoints exist, but most methods should require IAM, Cognito or a custom
/// authorizer.
///
/// Reported are, in files that use the CDK, options of `addMethod`, `Method` and `CfnMethod`
/// whose `authorizationType` is `AuthorizationType.NONE` or `"NONE"`.
pub(crate) struct ApiWithoutAuthorization(RuleInfo);

impl ApiWithoutAuthorization {
    pub(crate) fn new() -> Self {
        Self(info(
            "api-without-authorization",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "an API Gateway method is defined without any authorization",
        ))
    }
}

impl Default for ApiWithoutAuthorization {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ApiWithoutAuthorization {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws-cdk") || !cx.text().contains("NONE") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(NEW_EXPR)) {
            if !matches!(crate::syntax::callee_name(call), Some("addMethod" | "Method" | "CfnMethod")) {
                continue;
            }
            let none = calls::args(call).iter().any(|a| {
                calls::property(*a, "authorizationType").is_some_and(|v| {
                    v.last_token().is_some_and(|t| t.text() == b"NONE")
                        || string_constant(v).as_deref() == Some("NONE")
                })
            });
            if none {
                cx.report(call, "this API method can be called without authorization").emit();
            }
        }
    }
}
