use tx0_php::kind::LITERAL;
use tx0_rule::Context;

use crate::syntax::string_value;

rule! {
    /// `'10.0.4.17'`: an address written in the code ties it to one network, has to be
    /// changed in a release when the server moves, and tells a reader of the code where
    /// the systems are. Read it from configuration. Loopback, unspecified and broadcast
    /// addresses, the documentation ranges and numbers that read like object identifiers
    /// (`'2.5.29.35'`, `'1.3.101.112'`) are left alone.
    HardcodedIpAddress,
    "hardcoded-ip-address",
    Strict,
    Note,
    ["security", "cwe-547"],
    "an IP address is written in the code",
}

fn address(text: &str) -> Option<[u8; 4]> {
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut out = [0u8; 4];
    for (slot, part) in out.iter_mut().zip(&parts) {
        if part.is_empty() || part.len() > 3 || (part.len() > 1 && part.starts_with('0')) {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    Some(out)
}

fn reported(ip: [u8; 4]) -> bool {
    !matches!(ip, [127 | 0 | 255 | 224..=239, ..] | [192, 0, 2, _] | [198, 51, 100, _] | [203, 0, 113, _])
        && !object_identifier(ip)
}

/// Whether four numbers read like an object identifier of ASN.1, as the `'2.5.29.35'` of an
/// X.509 extension or the `'1.3.101.112'` of Ed25519: they start under the ISO
/// (`1.2`, `1.3`) or joint ISO-ITU (`2.5`, `2.16`, `2.23`) arcs, which public addresses do
/// not use.
fn object_identifier(ip: [u8; 4]) -> bool {
    matches!(ip, [1, 2 | 3, ..] | [2, 5 | 16 | 23, ..])
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(LITERAL)
        .filter(|l| l.text().len() <= 17 && l.text().split(|b| *b == b'.').count() == 4)
        .filter_map(|l| Some((l, string_value(l)?)))
        .filter(|(_, s)| address(s).is_some_and(reported))
        .collect();
    for (node, text) in found {
        cx.report(node, format!("the address `{text}` is written in the code"))
            .note("read it from configuration")
            .emit();
    }
}
