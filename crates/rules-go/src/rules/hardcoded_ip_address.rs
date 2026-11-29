use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{IMPORT_SPEC, LITERAL, STRING};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::string_value;

/// `conn, err := net.Dial("tcp", "10.20.0.7:5432")`: an address written into the program
/// ties it to one network layout. When the host moves, the program must be rebuilt, and
/// an address that is reused later may reach a machine nobody intended. Addresses belong
/// in configuration.
///
/// Reported are string literals that hold exactly an IPv4 address, optionally with a port,
/// other than the loopback range `127.0.0.0/8`, `0.0.0.0`, `255.255.255.255` and the
/// ranges reserved for documentation. Strings that look like version numbers, with a part
/// that has a leading zero, are left alone. Addresses in tests, examples and defaults are
/// common, so the rule is strict.
pub(crate) struct HardcodedIpAddress(RuleInfo);

impl HardcodedIpAddress {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-ip-address",
            Tier::Strict,
            Level::Warning,
            &["security", "maintainability"],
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
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING) else { continue };
            if literal.parent().is_some_and(|p| p.kind() == IMPORT_SPEC) {
                continue;
            }
            // An address has at least seven characters and dots; without a backslash the
            // value is the text between the quotes, so most strings are left before decoding.
            let raw = token.text();
            if raw.len() < 9 || !raw.contains(&b'.') && !raw.contains(&b'\\') {
                continue;
            }
            let Some(value) = string_value(raw) else { continue };
            let Some(address) = ipv4(&value) else { continue };
            cx.report(literal, format!("the IP address {address} is written into the source"))
                .note("read addresses from configuration")
                .emit();
        }
    }
}

/// The address in a string that is exactly an IPv4 address with an optional port, unless
/// it is a loopback, unspecified, broadcast or documentation address.
fn ipv4(value: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(value).ok()?;
    let host = match text.rsplit_once(':') {
        Some((host, port))
            if !port.is_empty() && port.len() <= 5 && port.bytes().all(|b| b.is_ascii_digit()) =>
        {
            host
        }
        Some(_) => return None,
        None => text,
    };
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut octets = [0u8; 4];
    for (octet, part) in octets.iter_mut().zip(&parts) {
        let valid = !part.is_empty() && part.len() <= 3 && part.bytes().all(|b| b.is_ascii_digit());
        if !valid || (part.len() > 1 && part.starts_with('0')) {
            return None;
        }
        *octet = part.parse().ok()?;
    }
    let reserved = octets[0] == 127
        || octets == [0, 0, 0, 0]
        || octets == [255, 255, 255, 255]
        || octets[..3] == [192, 0, 2]
        || octets[..3] == [198, 51, 100]
        || octets[..3] == [203, 0, 113];
    (!reserved).then(|| host.to_owned())
}
