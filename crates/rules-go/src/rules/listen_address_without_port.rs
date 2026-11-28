use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `http.ListenAndServe("8080", nil)`: a TCP address is a host and a port joined by a
/// colon, so `"8080"` is read as a host name without a port and the call fails at once.
/// `":8080"` listens on the port on every interface.
///
/// Reported is a constant address without a colon given to `http.ListenAndServe`,
/// `http.ListenAndServeTLS`, or, with a constant `tcp` or `udp` network, to `net.Listen`,
/// `net.ListenPacket`, `net.Dial` and `net.DialTimeout`. The empty address, which means
/// the default port, is left alone.
pub(crate) struct ListenAddressWithoutPort(RuleInfo);

impl ListenAddressWithoutPort {
    pub(crate) fn new() -> Self {
        Self(info(
            "listen-address-without-port",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a network address has no colon before its port, so the call fails",
        ))
    }
}

impl Default for ListenAddressWithoutPort {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ListenAddressWithoutPort {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"net/http") && !scope::imports(tree, b"net") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let args = arguments(call);
            let address = match called(&scopes, call) {
                Some((b"net/http", b"ListenAndServe" | b"ListenAndServeTLS")) => args.first(),
                Some((b"net", b"Listen" | b"ListenPacket" | b"Dial" | b"DialTimeout")) => {
                    let network = args.first().and_then(|n| scopes.constant_string(*n)).unwrap_or_default();
                    if !network.starts_with(b"tcp") && !network.starts_with(b"udp") {
                        continue;
                    }
                    args.get(1)
                }
                _ => continue,
            };
            let Some(&address) = address else { continue };
            let Some(value) = scopes.constant_string(address) else { continue };
            if value.is_empty() || value.contains(&b':') {
                continue;
            }
            cx.report(address, "the address has no `:` before the port")
                .note("write `:port` to listen on every interface, or `host:port`")
                .emit();
        }
    }
}
