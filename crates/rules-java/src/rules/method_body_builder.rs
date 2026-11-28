use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LAMBDA_EXPR, NAME, PARAM};

use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// In the class file API, `withMethod(name, type, flags, m -> m.withCode(code))` builds a
/// method only to give it code. `withMethodBody(name, type, flags, code)` says that in one
/// step.
///
/// Reported is a call of `withMethod` with four arguments whose last is a lambda with one
/// parameter that only calls `withCode` on it.
pub(crate) struct MethodBodyBuilder(RuleInfo);

impl MethodBodyBuilder {
    pub(crate) fn new() -> Self {
        Self(info(
            "method-body-builder",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class file builder adds a method through `withMethod` with a lambda that only sets its code, which `withMethodBody` takes directly",
        ))
    }
}

impl Default for MethodBodyBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MethodBodyBuilder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["withMethod"]) {
            if call.arg_count() != 4 {
                continue;
            }
            let Some(lambda) = call.arguments().last().map(unparen).filter(|l| l.kind() == LAMBDA_EXPR)
            else {
                continue;
            };
            let param = lambda
                .descendants()
                .find(|d| d.kind() == PARAM)
                .and_then(|p| p.child(NAME))
                .map(tx0_syntax::SyntaxNode::text);
            let Some(body) = lambda.children().last() else { continue };
            let body = if body.kind() == tx0_java::kind::BLOCK && body.children().count() == 1 {
                body.first_child().and_then(tx0_syntax::SyntaxNode::first_child).unwrap_or(body)
            } else {
                body
            };
            let only_code = Call::of(body)
                .is_some_and(|c| c.named("withCode") && c.receiver.is_some_and(|r| Some(r.text()) == param));
            if only_code {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "`withMethodBody` sets the code of a method directly").emit();
        }
    }
}
