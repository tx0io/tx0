use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_TYPE, TYPE_ARGS};

use super::support::{calls_named, news_of};
use crate::scope::Scopes;
use crate::types::is_class;

/// `URL.equals` and `URL.hashCode` resolve the host name to compare addresses, as their
/// documentation warns: each call may wait for DNS, and two URLs of virtual hosts on one
/// address count as equal. Keeping URLs in a `HashSet` or as `HashMap` keys does the same
/// on every lookup. `URI` compares by text.
///
/// Reported is `equals` or `hashCode` called on a `java.net.URL` variable, and a set or map
/// of URLs created with `URL` as its element or key type.
pub(crate) struct UrlEquality(RuleInfo);

impl UrlEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "url-equality",
            Tier::Recommended,
            Level::Warning,
            &["bug", "performance"],
            "URL objects are compared with equals or hashCode, which resolve host names over the network",
        ))
    }
}

impl Default for UrlEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UrlEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL, tx0_java::kind::NEW_EXPR]).tokens(&[
            "equals",
            "hashCode",
            "HashSet",
            "HashMap",
            "LinkedHashSet",
            "LinkedHashMap",
            "ConcurrentHashMap",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["equals", "hashCode"]) {
            if call.receiver.is_some_and(|r| is_class(&scopes, r, "java.net.URL")) {
                found.push((node, "`URL` compares by resolving host names over the network"));
            }
        }
        for new in news_of(cx, &["HashSet", "HashMap", "LinkedHashSet", "LinkedHashMap", "ConcurrentHashMap"])
        {
            let key = new
                .child(CLASS_TYPE)
                .and_then(|t| t.child(TYPE_ARGS))
                .and_then(tx0_syntax::SyntaxNode::first_child);
            if key.is_some_and(|k| crate::decl::names_type(&scopes, k, "java.net.URL")) {
                found.push((new, "`URL` keys are compared by resolving host names over the network"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
