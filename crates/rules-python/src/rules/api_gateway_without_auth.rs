use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, IDENT};
use tx0_rule::{Context, Rule};

use crate::api::imports_from;

use super::info;

/// A method without an authorizer is open to every client on the internet. Public endpoints
/// exist, but they are the exception; an IAM, Cognito or custom authorizer limits the rest.
pub(crate) struct ApiGatewayWithoutAuth(RuleInfo);

impl ApiGatewayWithoutAuth {
    pub(crate) fn new() -> Self {
        Self(info(
            "api-gateway-without-auth",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-306"],
            "an AWS CDK API Gateway method is declared with `AuthorizationType.NONE`, so anyone can call it",
        ))
    }
}

impl Default for ApiGatewayWithoutAuth {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ApiGatewayWithoutAuth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("AuthorizationType") || !imports_from(cx, "aws_cdk") {
            return;
        }
        for attr in cx.nodes_of(ATTRIBUTE_EXPR) {
            let none = attr.child_token(IDENT).is_some_and(|t| t.text() == b"NONE")
                && attr.first_child().is_some_and(|b| b.text().ends_with(b"AuthorizationType"));
            if none {
                cx.report(attr, "this API method needs no authorization").emit();
            }
        }
    }
}
