use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{calls, int_value, string_value, unparen};

rule! {
    /// `openssl_pkey_new(['private_key_bits' => 1024])`: RSA keys under 2048 bits can be
    /// factored with resources that are within reach today. Use 2048 bits at least, or
    /// an elliptic curve key.
    WeakRsaKey,
    "weak-rsa-key",
    Default,
    Error,
    ["security", "cwe-326"],
    "a key pair is generated with fewer than 2048 bits",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("private_key_bits") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx).filter(|c| matches!(c.name(), "openssl_pkey_new" | "openssl_csr_new")) {
        let options = if call.name() == "openssl_pkey_new" { call.arg(0) } else { call.arg(1) };
        let Some(options) = options.map(unparen).filter(|o| o.kind() == ARRAY_EXPR) else { continue };
        for element in options.children() {
            let mut parts = element.children();
            let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
            if string_value(key).as_deref() != Some("private_key_bits") {
                continue;
            }
            if let Some(bits) = int_value(value).filter(|b| *b < 2048) {
                found.push((value, bits));
            }
        }
    }
    for (value, bits) in found {
        cx.report(value, format!("a {bits}-bit key is too short")).note("use at least 2048 bits").emit();
    }
}
