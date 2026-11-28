use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::LITERAL;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::string_value;

/// An IP address written in the code, as `"10.0.12.7"`, ties the program to one network:
/// moving a service means a new release, and the address is visible to everyone who reads
/// the code. Configuration keeps it apart.
///
/// Reported are string literals that are an IPv4 address, optionally with a port. Addresses
/// that are the same everywhere are left alone: the loopback range `127.x.x.x`, `0.0.0.0`,
/// the broadcast address and the documentation ranges `192.0.2.x`, `198.51.100.x` and
/// `203.0.113.x`.
pub(crate) struct HardcodedIp(RuleInfo);

impl HardcodedIp {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-ip-address",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an IP address is written in the code as a string",
        ))
    }
}

impl Default for HardcodedIp {
    fn default() -> Self {
        Self::new()
    }
}

/// The address part of a literal if it is an IPv4 address, with or without a port.
fn ipv4(value: &str) -> Option<[u8; 4]> {
    let host = value.split_once(':').map_or(value, |(h, port)| {
        if port.chars().all(|c| c.is_ascii_digit()) && !port.is_empty() { h } else { "" }
    });
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut out = [0u8; 4];
    for (slot, part) in out.iter_mut().zip(&parts) {
        if part.is_empty() || part.len() > 3 || !part.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    Some(out)
}

impl Rule for HardcodedIp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            // At least `"1.2.3.4"`, quotes included, and starting with a digit.
            let raw = literal.first_token().map_or(&b""[..], |t| t.text());
            if raw.len() < 9 || !raw[1].is_ascii_digit() {
                continue;
            }
            let Some(value) = string_value(literal) else { continue };
            let Some(address) = ipv4(&value) else { continue };
            let universal = address[0] == 127
                || address == [0, 0, 0, 0]
                || address == [255, 255, 255, 255]
                || matches!(address, [192, 0, 2, _] | [198, 51, 100, _] | [203, 0, 113, _]);
            if !universal {
                found.push((literal, value));
            }
        }
        for (literal, value) in found {
            cx.report(literal, format!("the address `{value}` is written in the code")).emit();
        }
    }
}
