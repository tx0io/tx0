use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{LITERAL, STRING};

use super::info;
use crate::syntax::string_value;

/// An IP address written into the source ties the program to one network layout: moving a
/// service means a code change, and the address reveals infrastructure to every reader.
/// Configuration or a host name keeps it apart.
///
/// Reported are string literals that are an IPv4 address, optionally with a port, other
/// than loopback, unspecified and broadcast addresses and those reserved for
/// documentation (`192.0.2.0/24`, `198.51.100.0/24` and `203.0.113.0/24`). Strings with
/// four numbers that look like versions, such as `"1.2.3.4"`, cannot be told apart, which
/// is why this is a strict rule.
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

/// The four parts of an IPv4 address with an optional port, if the text is one.
fn address(text: &str) -> Option<[u8; 4]> {
    let host = match text.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => host,
        Some(_) => return None,
        None => text,
    };
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut out = [0u8; 4];
    for (slot, part) in out.iter_mut().zip(parts) {
        if part.is_empty() || part.len() > 3 || (part.len() > 1 && part.starts_with('0')) {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    Some(out)
}

fn reserved(ip: [u8; 4]) -> bool {
    matches!(
        ip,
        [127, ..]
            | [0, 0, 0, 0]
            | [255, 255, 255, 255]
            | [192, 0, 2, _]
            | [198, 51, 100, _]
            | [203, 0, 113, _]
    )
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
            // An address has at least three dots and seven bytes besides the quotes.
            let Some(token) = literal.first_token().filter(|t| {
                t.kind() == STRING && t.text().len() >= 9 && t.text().split(|b| *b == b'.').count() >= 4
            }) else {
                continue;
            };
            let Some(text) = string_value(token.text()) else { continue };
            let Some(ip) = address(&text) else { continue };
            if !reserved(ip) {
                cx.report(literal, format!("`{text}` is the address of a particular machine")).emit();
            }
        }
    }
}
