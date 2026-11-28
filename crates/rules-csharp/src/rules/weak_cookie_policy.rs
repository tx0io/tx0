use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::MEMBER_ACCESS;
use tx0_rule::{Context, Rule};

use super::info;

/// `CookieSecurePolicy.None` lets cookies travel over unencrypted connections, where they
/// can be read and replayed, and `HttpOnlyPolicy.None` lets scripts, including injected
/// ones, read them. The policies of ASP.NET Core apply to every cookie of the app.
pub(crate) struct WeakCookiePolicy(RuleInfo);

impl WeakCookiePolicy {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-cookie-policy",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-614"],
            "a cookie policy sends cookies over plain HTTP or lets scripts read them",
        ))
    }
}

impl Default for WeakCookiePolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakCookiePolicy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Policy.None"]) {
            return;
        }
        for access in cx.nodes_of(MEMBER_ACCESS) {
            let text = access.text();
            if text.ends_with(b"CookieSecurePolicy.None") || text.ends_with(b"HttpOnlyPolicy.None") {
                let shown = String::from_utf8_lossy(text).into_owned();
                cx.report(access, format!("`{shown}` weakens the protection of every cookie")).emit();
            }
        }
    }
}
