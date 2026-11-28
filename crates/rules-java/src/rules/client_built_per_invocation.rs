use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_DECL};

use super::aws_client_without_region::client_chain;
use crate::decl;
use crate::syntax::Call;

/// A Lambda container serves many invocations. A client or connection made in the handler
/// method is rebuilt each time, with its TLS handshakes and connection pools; made in a
/// field or the constructor, it is reused while the container lives.
///
/// Reported is `build()` of a client builder, `create()` of a class whose name ends in
/// `Client`, and `DriverManager.getConnection` inside `handleRequest` of a class that
/// implements `RequestHandler` or `RequestStreamHandler`.
pub(crate) struct ClientBuiltPerInvocation(RuleInfo);

impl ClientBuiltPerInvocation {
    pub(crate) fn new() -> Self {
        Self(info(
            "client-built-per-invocation",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "an AWS Lambda handler creates an SDK client or a database connection on every invocation instead of once per container",
        ))
    }
}

impl Default for ClientBuiltPerInvocation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClientBuiltPerInvocation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !decl::has_supertype(class, "RequestHandler")
                && !decl::has_supertype(class, "RequestStreamHandler")
            {
                continue;
            }
            for method in decl::members(class)
                .filter(|m| m.kind() == METHOD_DECL && decl::name(*m) == Some(b"handleRequest"))
            {
                for node in method.descendants().filter(|d| d.kind() == tx0_java::kind::METHOD_CALL) {
                    let Some(call) = Call::of(node) else { continue };
                    let heavy = (call.named("build") && client_chain(node).is_some())
                        || (call.named("create")
                            && call.arg_count() == 0
                            && call.receiver.is_some_and(|r| r.text().ends_with(b"Client")))
                        || (call.named("getConnection")
                            && call.receiver.is_some_and(|r| r.text() == b"DriverManager"));
                    if heavy {
                        found.push(node);
                    }
                }
            }
        }
        for node in found {
            cx.report(node, "this is created on every invocation instead of once per container").emit();
        }
    }
}
