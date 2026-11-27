use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;

/// In SAML, a comment inside a signed element such as `admin<!---->@evil.com` does not
/// change the signature, but a parser that keeps comments may return only the text before
/// it. Parser pools for SAML must ignore comments.
///
/// Reported is `setIgnoreComments(false)`.
pub(crate) struct XmlCommentsKept(RuleInfo);

impl XmlCommentsKept {
    pub(crate) fn new() -> Self {
        Self(info(
            "xml-comments-kept",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-287"],
            "an XML parser pool for SAML keeps comments, which lets a comment split a signed value and change what is read",
        ))
    }
}

impl Default for XmlCommentsKept {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for XmlCommentsKept {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setIgnoreComments"]) {
            if call.arguments().next().is_some_and(|a| a.text() == b"false") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "keeping comments lets them split signed values").emit();
        }
    }
}
