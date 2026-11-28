use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// An address written in the code has to be changed in the code when the server moves, and
/// often ends up pointing test builds at production or the other way round. Loopback,
/// the any-address, broadcast and private ranges are left out, and so are addresses that
/// start with 1 or 2, which are mostly object identifiers.
pub(crate) struct HardcodedIp(RuleInfo);

impl HardcodedIp {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-ip-address",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-1051"],
            "a string literal holds a public network address",
        ))
    }
}

impl Default for HardcodedIp {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedIp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(STRING_TEMPLATE) {
            let Some(value) = string_value(node) else { continue };
            let host = value
                .trim_start_matches("http://")
                .trim_start_matches("https://")
                .split(['/', ':'])
                .next()
                .unwrap_or("");
            let parts: Vec<&str> = host.split('.').collect();
            if parts.len() != 4
                || !parts
                    .iter()
                    .all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit()))
            {
                continue;
            }
            let octets: Vec<u32> = parts.iter().filter_map(|p| p.parse().ok()).collect();
            if octets.len() != 4 || octets.iter().any(|o| *o > 255) {
                continue;
            }
            // Object identifiers such as `2.5.4.3` look like addresses and start with 0, 1 or 2.
            let local = matches!(octets[0], 0..=2 | 10 | 127 | 255)
                || octets[0] == 192 && octets[1] == 168
                || octets[0] == 172 && (16..32).contains(&octets[1])
                || octets[0] == 169 && octets[1] == 254;
            if local {
                continue;
            }
            cx.report(node, format!("the address `{host}` is written in the code"))
                .note("read it from configuration")
                .emit();
        }
    }
}
