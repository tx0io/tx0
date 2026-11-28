use tx0_rule::Context;

use crate::syntax::{Call, calls, string_value, unparen};

rule! {
    /// `openssl_encrypt($data, 'aes-256-cbc', $key, 0, '1234567890123456')`: an IV written
    /// in the code is the same for every message, so equal plaintexts encrypt to equal
    /// ciphertexts and, in CBC and GCM, patterns or the key stream leak. Make a fresh IV
    /// per message with `random_bytes(openssl_cipher_iv_length($method))` and store it
    /// beside the ciphertext.
    StaticInitializationVector,
    "static-initialization-vector",
    Default,
    Error,
    ["security", "cwe-329"],
    "data is encrypted with an initialization vector fixed in the code",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("openssl_encrypt") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx).filter(|c| c.name() == "openssl_encrypt") {
        let Some(iv) = call.arg(4) else { continue };
        let fixed = string_value(iv).is_some_and(|s| !s.is_empty())
            || Call::of(unparen(iv))
                .is_some_and(|c| c.name() == "str_repeat" && c.arg(0).and_then(string_value).is_some());
        if fixed {
            found.push(iv);
        }
    }
    for iv in found {
        cx.report(iv, "the initialization vector is the same for every message")
            .note("make a fresh one with `random_bytes` for each message")
            .emit();
    }
}
