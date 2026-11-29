use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::STRING_LIT;
use tx0_rule::{Context, Rule, Triggers};

use crate::syntax::string_value;

use super::info;

/// An address in the code ties the program to one network: moving a server means a new
/// release, and the address is visible to everyone who reads the code. Configuration or name
/// resolution keeps it out. Reported are string literals that consist of an IPv4 address,
/// except loopback, `0.0.0.0`, broadcast and the ranges reserved for documentation, which
/// are not addresses of real machines.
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
        Triggers::nodes(&[STRING_LIT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(STRING_LIT) {
            // Quotes and an address take 9 to 17 bytes.
            if !(9..=17).contains(&literal.text().len()) || !literal.text().contains(&b'.') {
                continue;
            }
            let Some(value) = string_value(literal) else { continue };
            let Some(octets) = ipv4(&value.value) else { continue };
            let reserved = octets[0] == 127
                || octets == [0, 0, 0, 0]
                || octets == [255, 255, 255, 255]
                || matches!(octets, [192, 0, 2, _] | [198, 51, 100, _] | [203, 0, 113, _]);
            if !reserved {
                let text = String::from_utf8_lossy(&value.value).into_owned();
                cx.report(literal, format!("the IP address `{text}` is written in the source")).emit();
            }
        }
    }
}

/// The four numbers of a dotted IPv4 address, each written without leading zeros.
fn ipv4(text: &[u8]) -> Option<[u8; 4]> {
    let parts: Vec<&[u8]> = text.split(|&b| b == b'.').collect();
    let [a, b, c, d] = parts.as_slice() else { return None };
    let mut out = [0u8; 4];
    for (slot, part) in out.iter_mut().zip([a, b, c, d]) {
        if part.is_empty()
            || part.len() > 3
            || !part.iter().all(u8::is_ascii_digit)
            || (part.len() > 1 && part[0] == b'0')
        {
            return None;
        }
        *slot = std::str::from_utf8(part).ok()?.parse().ok()?;
    }
    Some(out)
}
