use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, ATTRIBUTE_EXPR, IDENT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, Keyword, calls_named, keyword_constant, qualified};
use crate::scope::Scopes;

/// `requests.get(url, verify=False)`, `ssl._create_unverified_context()`: without
/// checking the server's certificate and name, anyone on the network path can pose as the
/// server and read or change the traffic (CWE-295).
///
/// Reported are `verify=False` in calls of `requests` and `httpx` and in the clients and
/// resources of `boto3`, the unverified context
/// functions of `ssl`, `cert_reqs=ssl.CERT_NONE`, and assignments of `ssl.CERT_NONE` to
/// `verify_mode` or of `False` to `check_hostname`.
pub(crate) struct TlsVerifyDisabled(RuleInfo);

impl TlsVerifyDisabled {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "tls-verify-disabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-295"],
            "the certificate or host name of a TLS server is not checked",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for TlsVerifyDisabled {
    fn default() -> Self {
        Self::new()
    }
}

const CLIENTS: &[&str] = &[
    "requests.get",
    "requests.post",
    "requests.put",
    "requests.patch",
    "requests.delete",
    "requests.head",
    "requests.options",
    "requests.request",
    "httpx.get",
    "httpx.post",
    "httpx.put",
    "httpx.patch",
    "httpx.delete",
    "httpx.head",
    "httpx.options",
    "httpx.request",
    "httpx.stream",
    "httpx.Client",
    "httpx.AsyncClient",
    "boto3.client",
    "boto3.resource",
    "ssl._create_unverified_context",
    "ssl._create_stdlib_context",
    "ssl.wrap_socket",
];

impl Rule for TlsVerifyDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, CLIENTS) {
            let Some(args) = Args::of(call) else { continue };
            if name.starts_with("ssl._create") {
                if name.contains("unverified") {
                    cx.report(call, format!("`{name}` makes a context that checks no certificate")).emit();
                }
                continue;
            }
            if args.keyword("verify").and_then(keyword_constant) == Some(Keyword::False) {
                cx.report(call, format!("`{name}` is told not to check the server's certificate"))
                    .note("anyone on the network path can pose as the server")
                    .emit();
                continue;
            }
            let Some(scopes) = scopes.as_ref() else { continue };
            if args.keyword("cert_reqs").is_some_and(|v| is_cert_none(scopes, v)) {
                cx.report(call, format!("`{name}` is told not to check certificates")).emit();
            }
        }
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let Some((target, value)) = crate::syntax::two_children(stmt) else { continue };
            if target.kind() != ATTRIBUTE_EXPR {
                continue;
            }
            let Some(attr) = target.child_token(IDENT) else { continue };
            let off = match attr.text() {
                b"check_hostname" => keyword_constant(value) == Some(Keyword::False),
                b"verify_mode" if crate::api::guess(cx, value).is_some_and(|g| g.ends_with("CERT_NONE")) => {
                    let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                    is_cert_none(scopes, value)
                }
                _ => false,
            };
            if off {
                let what = String::from_utf8_lossy(attr.text()).into_owned();
                cx.report(stmt, format!("setting `{what}` this way turns off a check of the TLS server"))
                    .emit();
            }
        }
    }
}

fn is_cert_none(scopes: &Scopes<'_>, value: tx0_syntax::SyntaxNode<'_>) -> bool {
    qualified(scopes, value).is_some_and(|q| q == "ssl.CERT_NONE" || q == "ssl.VerifyMode.CERT_NONE")
}
