use tx0_c::kind::{LITERAL, STRING_LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::string_contents;

/// `connect_to("10.20.30.40", 443)`: an address written into the code cannot change
/// without a new build, and often names a host of one environment, which then leaks into
/// others. Addresses belong in configuration.
///
/// A string literal counts when it is a dotted IPv4 address, optionally with a port.
/// Addresses that are fixed by definition are left alone: loopback, the unspecified and
/// broadcast addresses, and the ranges reserved for documentation.
pub(crate) struct HardcodedIpAddress(RuleInfo);

impl HardcodedIpAddress {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-ip-address",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-547"],
            "an IP address is written into the source as a string literal",
        ))
    }
}

impl Default for HardcodedIpAddress {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedIpAddress {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING_LITERAL) else { continue };
            let Some(text) = string_contents(token) else { continue };
            let Some(address) = ipv4(text) else { continue };
            if fixed(address) {
                continue;
            }
            cx.report(literal, "an IP address is written into the code")
                .note("read addresses from configuration, so that they can change without a new build")
                .emit();
        }
    }
}

/// The four parts of a dotted IPv4 address, optionally followed by `:port`.
fn ipv4(text: &[u8]) -> Option<[u8; 4]> {
    let text = std::str::from_utf8(text).ok()?;
    let host = match text.split_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => host,
        Some(_) => return None,
        None => text,
    };
    let mut out = [0u8; 4];
    let mut parts = host.split('.');
    for slot in &mut out {
        let part = parts.next()?;
        if part.is_empty() || part.len() > 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if part.len() > 1 && part.starts_with('0') {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}

/// Whether an address is fixed by definition: loopback, unspecified, broadcast, or for
/// documentation.
fn fixed(a: [u8; 4]) -> bool {
    a[0] == 127
        || a == [0, 0, 0, 0]
        || a == [255, 255, 255, 255]
        || (a[0], a[1], a[2]) == (192, 0, 2)
        || (a[0], a[1], a[2]) == (198, 51, 100)
        || (a[0], a[1], a[2]) == (203, 0, 113)
}

#[cfg(test)]
mod tests {
    use super::ipv4;

    #[test]
    fn addresses() {
        assert_eq!(ipv4(b"10.0.0.1"), Some([10, 0, 0, 1]));
        assert_eq!(ipv4(b"10.0.0.1:80"), Some([10, 0, 0, 1]));
        assert_eq!(ipv4(b"1.2.3"), None);
        assert_eq!(ipv4(b"256.1.1.1"), None);
        assert_eq!(ipv4(b"1.2.3.4.5"), None);
        assert_eq!(ipv4(b"01.2.3.4"), None);
        assert_eq!(ipv4(b"version 1.2.3.4"), None);
    }
}
