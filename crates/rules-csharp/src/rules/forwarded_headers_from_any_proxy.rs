use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls_named, text_has};

/// The forwarded headers middleware of ASP.NET Core takes the client address and scheme from
/// `X-Forwarded-For` and `X-Forwarded-Proto`, but only from the proxies and networks it
/// knows. Clearing `KnownProxies` and `KnownNetworks` makes it believe these headers from
/// any sender, so a client can claim any address, past rate limits, address filters and
/// logs, and any scheme. Listing the addresses of the real proxies keeps the protection.
pub(crate) struct ForwardedHeadersFromAnyProxy(RuleInfo);

impl ForwardedHeadersFromAnyProxy {
    pub(crate) fn new() -> Self {
        Self(info(
            "forwarded-headers-from-any-proxy",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-348"],
            "the forwarded headers of every sender are trusted, so clients can claim any address",
        ))
    }
}

impl Default for ForwardedHeadersFromAnyProxy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForwardedHeadersFromAnyProxy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["KnownProxies", "KnownNetworks", "KnownIPNetworks"]) {
            return;
        }
        for call in calls_named(cx, &["Clear"]) {
            let Some(receiver) = call.receiver else { continue };
            let text = receiver.text();
            let list = [&b"KnownProxies"[..], b"KnownNetworks", b"KnownIPNetworks"]
                .into_iter()
                .find(|l| text == *l || (text.ends_with(l) && text[..text.len() - l.len()].ends_with(b".")));
            let Some(list) = list else { continue };
            let list = String::from_utf8_lossy(list).into_owned();
            cx.report(
                call.node,
                format!("clearing `{list}` makes forwarded headers trusted from any sender"),
            )
            .note("add the addresses of the real proxies or their network instead")
            .emit();
        }
    }
}
