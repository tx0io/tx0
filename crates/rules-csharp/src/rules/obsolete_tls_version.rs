use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::MEMBER_ACCESS;
use tx0_rule::{Context, Rule};

use super::info;

/// SSL 3.0 and TLS 1.0 and 1.1 are deprecated by RFC 8996 and disabled by current operating
/// systems; choosing them by name keeps them enabled where the system default would not.
/// Leaving the protocol to the operating system, or naming TLS 1.2 and 1.3, is safer.
pub(crate) struct ObsoleteTlsVersion(RuleInfo);

impl ObsoleteTlsVersion {
    pub(crate) fn new() -> Self {
        Self(info(
            "obsolete-tls-version",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "SSL 3.0, TLS 1.0 or TLS 1.1 is selected explicitly, protocols with known attacks",
        ))
    }
}

impl Default for ObsoleteTlsVersion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObsoleteTlsVersion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Protocol"]) {
            return;
        }
        for access in cx.nodes_of(MEMBER_ACCESS) {
            let Some(owner) = access.first_child() else { continue };
            let owner_text = owner.text();
            if !(owner_text.ends_with(b"SslProtocols") || owner_text.ends_with(b"SecurityProtocolType")) {
                continue;
            }
            let Some(member) = access.child_tokens().last() else { continue };
            let name = member.text();
            if matches!(name, b"Ssl2" | b"Ssl3" | b"Tls" | b"Tls11") {
                let shown = String::from_utf8_lossy(name).into_owned();
                cx.report(access, format!("`{shown}` is an obsolete protocol version"))
                    .note("let the operating system choose, or use TLS 1.2 or later")
                    .emit();
            }
        }
    }
}
