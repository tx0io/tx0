use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::CLASS_DECL;

use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// A synchronous invocation from one Lambda function to another keeps the caller running,
/// and billed, until the callee returns, and couples their timeouts. An asynchronous
/// invocation, a queue or a step function decouples them.
///
/// Reported is `build()` of an `InvokeRequest` builder that does not set an invocation
/// type, inside a class that implements `RequestHandler` or `RequestStreamHandler`.
pub(crate) struct SynchronousLambdaInvoke(RuleInfo);

impl SynchronousLambdaInvoke {
    pub(crate) fn new() -> Self {
        Self(info(
            "synchronous-lambda-invoke",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a Lambda function invokes another function and waits for it, paying for both while one only waits",
        ))
    }
}

impl Default for SynchronousLambdaInvoke {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SynchronousLambdaInvoke {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let handler = cx.nodes_of(CLASS_DECL).any(|c| {
            crate::decl::has_supertype(c, "RequestHandler")
                || crate::decl::has_supertype(c, "RequestStreamHandler")
        });
        if !handler {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["build"]) {
            let mut current = call.receiver.map(unparen);
            let mut typed = false;
            let mut invoke = false;
            while let Some(expr) = current {
                let Some(inner) = Call::of(expr) else { break };
                if inner.named("invocationType") {
                    typed = true;
                }
                if inner.named("builder") {
                    invoke = inner.receiver.is_some_and(|r| r.text() == b"InvokeRequest");
                    break;
                }
                current = inner.receiver.map(unparen);
            }
            if invoke && !typed {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this invocation waits for the other function to finish").emit();
        }
    }
}
