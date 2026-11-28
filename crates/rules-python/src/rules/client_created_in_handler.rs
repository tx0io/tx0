use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, IDENT, MODULE};
use tx0_rule::{Context, Rule};

use crate::api::calls_named;
use crate::defs::Params;

use super::info;

/// Code at module level runs once when a Lambda container starts and is reused by every
/// invocation it serves; a client created inside the handler repeats the setup, credential
/// lookup and connection on each call. Moving it to module level keeps it warm.
pub(crate) struct ClientCreatedInHandler(RuleInfo);

impl ClientCreatedInHandler {
    pub(crate) fn new() -> Self {
        Self(info(
            "client-created-in-handler",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "an AWS Lambda handler creates a boto3 client or resource on every invocation instead of once per container",
        ))
    }
}

impl Default for ClientCreatedInHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClientCreatedInHandler {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("boto3") || !cx.text().contains("context") {
            return;
        }
        let mut scopes = None;
        let names = ["boto3.client", "boto3.resource"];
        for (call, _) in calls_named(cx, &mut scopes, &names) {
            let Some(def) = call.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { continue };
            if def.parent().is_none_or(|p| p.kind() != MODULE) {
                continue;
            }
            let Some(params) = Params::of(def) else { continue };
            let names: Vec<&[u8]> = params
                .positional
                .iter()
                .filter_map(|p| p.child_token(IDENT).map(tx0_syntax::SyntaxToken::text))
                .collect();
            if names == [b"event".as_slice(), b"context"] {
                cx.report(call, "this client is created on every invocation; module level creates it once")
                    .emit();
            }
        }
    }
}
