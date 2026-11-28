use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, CLASS_TYPE};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{calls_named, news_of, receiver_is, string_value};
use crate::scope::Scopes;

/// `new URL("http://api.example.net/data")` connects without encryption, so the data and
/// any credentials sent with it can be read and changed on the way. The same holds for
/// `ftp://` and `telnet://`.
///
/// Only addresses passed to `new URL`, `new URI` or `URI.create` are reported, and not those
/// of the local machine (`localhost`, `127.0.0.1`, `[::1]`) or of the reserved example
/// domains.
pub(crate) struct CleartextUrl(RuleInfo);

impl CleartextUrl {
    pub(crate) fn new() -> Self {
        Self(info(
            "unencrypted-url",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-319"],
            "a connection address uses a protocol without encryption",
        ))
    }
}

impl Default for CleartextUrl {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CleartextUrl {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR, tx0_java::kind::METHOD_CALL])
            .tokens(&["URL", "URI", "create"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in news_of(cx, &["URL", "URI"]) {
            let class = expr.child(CLASS_TYPE).and_then(tx0_syntax::SyntaxNode::last_token);
            if class.is_some_and(|c| c.text() == b"URL" || c.text() == b"URI")
                && let Some(address) =
                    expr.child(ARG_LIST).and_then(tx0_syntax::SyntaxNode::first_child).and_then(cleartext)
            {
                found.push((expr, address));
            }
        }
        for (node, call) in calls_named(cx, &["create"]) {
            if receiver_is(&scopes, &call, "URI")
                && let Some(address) = call.arguments().next().and_then(cleartext)
            {
                found.push((node, address));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, scheme) in found {
            cx.report(node, format!("`{scheme}` sends data without encryption"))
                .note("the encrypted form, such as `https`, keeps the data private and unchanged")
                .emit();
        }
    }
}

/// The scheme of a literal address without encryption, if it is one that is reported.
fn cleartext(expr: SyntaxNode<'_>) -> Option<&'static str> {
    let value = string_value(expr)?.to_ascii_lowercase();
    let scheme = ["http", "ftp", "telnet"].into_iter().find(|s| value.starts_with(&format!("{s}://")))?;
    let host = value[scheme.len() + 3..].split(['/', ':', '?', '#']).next().unwrap_or("");
    let local = host.is_empty()
        || host == "localhost"
        || host.starts_with("127.")
        || host.starts_with('[')
        || host == "0.0.0.0"
        || [
            "example.com",
            "example.org",
            "example.net",
            ".example",
            ".test",
            ".localhost",
            ".invalid",
            ".local",
        ]
        .iter()
        .any(|d| host == d.trim_start_matches('.') || host.ends_with(d));
    (!local).then_some(scheme)
}
