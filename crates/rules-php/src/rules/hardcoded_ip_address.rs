use tx0_php::kind::LITERAL;
use tx0_rule::Context;

use crate::syntax::string_value;

rule! {
    /// `'10.0.4.17'`: an address written in the code ties it to one network, has to be
    /// changed in a release when the server moves, and tells a reader of the code where
    /// the systems are. Read it from configuration. Loopback, unspecified and broadcast
    /// addresses, and the documentation ranges, are left alone.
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
    !matches!(
        ip,
        [127, ..]
            | [0, ..]
            | [255, ..]
            | [192, 0, 2, _]
            | [198, 51, 100, _]
            | [203, 0, 113, _]
            | [224..=239, ..]
    )
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(LITERAL)
        .filter(|l| l.text().len() <= 17 && l.text().iter().filter(|b| **b == b'.').count() == 3)
        .filter_map(|l| Some((l, string_value(l)?)))
        .filter(|(_, s)| address(s).is_some_and(reported))
        .collect();
    for (node, text) in found {
        cx.report(node, format!("the address `{text}` is written in the code"))
            .note("read it from configuration")
            .emit();
    }
}
