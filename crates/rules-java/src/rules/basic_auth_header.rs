use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{calls_named, concat_operands, string_value};

/// An `Authorization: Basic ...` header carries the user name and password in Base64,
/// which anyone who sees the request decodes; over a connection without TLS, or into a log,
/// the credentials leak (CWE-522).
///
/// Reported is an `Authorization` header set through `setRequestProperty`, `setHeader`,
/// `addHeader` or `header` to a value that starts with the literal `Basic `.
pub(crate) struct BasicAuthHeader(RuleInfo);

impl BasicAuthHeader {
    pub(crate) fn new() -> Self {
        Self(info(
            "basic-auth-header",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-522"],
            "credentials are sent with HTTP basic authentication, which only encodes them",
        ))
    }
}

impl Default for BasicAuthHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BasicAuthHeader {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&[
            "setRequestProperty",
            "setHeader",
            "addHeader",
            "header",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setRequestProperty", "setHeader", "addHeader", "header"]) {
            let args: Vec<_> = call.arguments().collect();
            if args.len() != 2
                || !string_value(args[0]).is_some_and(|h| h.eq_ignore_ascii_case("authorization"))
            {
                continue;
            }
            let first = concat_operands(args[1]).first().and_then(|p| string_value(*p));
            if first.is_some_and(|v| v.starts_with("Basic ")) {
                found.push((node, "basic authentication only encodes the credentials"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
