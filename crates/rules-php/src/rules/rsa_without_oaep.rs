use tx0_rule::Context;

use crate::syntax::{calls, plain_name};

rule! {
    /// `openssl_public_encrypt($data, $out, $key)`: without a padding argument, and with
    /// `OPENSSL_PKCS1_PADDING` or `OPENSSL_NO_PADDING`, RSA encryption uses a padding that
    /// lets an attacker who can observe decryption errors recover the plaintext. Pass
    /// `OPENSSL_PKCS1_OAEP_PADDING`.
    RsaWithoutOaep,
    "rsa-without-oaep",
    Recommended,
    Warning,
    ["security", "cwe-780"],
    "RSA encryption is used without OAEP padding",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("openssl_public_encrypt") && !cx.text().contains("openssl_private_decrypt") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx).filter(|c| matches!(c.name(), "openssl_public_encrypt" | "openssl_private_decrypt"))
    {
        if call.has_unusual_args() {
            continue;
        }
        let weak = match call.arg(3) {
            None => true,
            Some(padding) => {
                plain_name(padding).is_some_and(|n| n == "openssl_pkcs1_padding" || n == "openssl_no_padding")
            }
        };
        if weak {
            found.push((call.node, call.name().to_owned()));
        }
    }
    for (node, name) in found {
        cx.report(node, format!("`{name}` uses a padding open to oracle attacks"))
            .note("pass `OPENSSL_PKCS1_OAEP_PADDING`")
            .emit();
    }
}
