use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{LAMBDA_EXPR, LOCAL_DECL, LOCAL_FUNCTION, METHOD_DECL, OBJECT_CREATION, USING_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{BODIES, enclosing_body};
use crate::types::{type_child, type_text};

/// Each `HttpClient` holds its own connections, and disposing it leaves its sockets waiting
/// for minutes before the system reclaims them. Creating one per request, as in `using var
/// client = new HttpClient();` inside a method, runs out of sockets under load. Share one
/// instance, or create clients through `IHttpClientFactory`.
pub(crate) struct NewHttpClient(RuleInfo);

impl NewHttpClient {
    pub(crate) fn new() -> Self {
        Self(info(
            "new-http-client",
            Tier::Recommended,
            Level::Warning,
            &["performance", "bug"],
            "an `HttpClient` is created for a single use, which can exhaust sockets",
        ))
    }
}

impl Default for NewHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NewHttpClient {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for creation in cx.nodes_of(OBJECT_CREATION) {
            let Some(name) = type_child(creation).map(type_text) else { continue };
            if name != "HttpClient" && name != "System.Net.Http.HttpClient" {
                continue;
            }
            let local = creation
                .ancestors()
                .take_while(|a| !BODIES.contains(&a.kind()))
                .any(|a| a.kind() == LOCAL_DECL || a.kind() == USING_STMT);
            let in_method = enclosing_body(creation).is_some_and(|b| {
                b.kind() == METHOD_DECL || b.kind() == LOCAL_FUNCTION || b.kind() == LAMBDA_EXPR
            });
            if local && in_method {
                cx.report(creation, "a new `HttpClient` is created for a single use")
                    .note("share one instance or use `IHttpClientFactory`")
                    .emit();
            }
        }
    }
}
