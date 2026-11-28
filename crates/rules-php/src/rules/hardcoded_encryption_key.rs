use tx0_rule::Context;

use crate::syntax::{call_args, calls, method_calls, plain_name, string_value};

rule! {
    /// `openssl_encrypt($data, $method, 'my-secret-key')` or `sodium_crypto_secretbox($m,
    /// $n, 'k...')`: a key written in the code is known to everyone who can read the code
    /// or its history, and cannot be changed without a release. Load it from the
    /// environment or a key store. Fixed HMAC keys, which code uses on purpose to
    /// separate the hashes of one purpose from another, are left alone.
    HardcodedEncryptionKey,
    "hardcoded-encryption-key",
    Default,
    Error,
    ["security", "cwe-321"],
    "data is encrypted with a key written in the code",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("crypt") && !cx.text().contains("sodium") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx) {
        let key = match call.name() {
            "openssl_encrypt" | "openssl_decrypt" => call.arg(2),
            "sodium_crypto_secretbox"
            | "sodium_crypto_secretbox_open"
            | "sodium_crypto_aead_xchacha20poly1305_ietf_encrypt" => {
                call.arg(call.arg_count().saturating_sub(1))
            }
            _ => None,
        };
        if let Some(key) = key.filter(|k| string_value(*k).is_some_and(|s| s.len() >= 4)) {
            found.push(key);
        }
    }
    for (call, name) in method_calls(cx) {
        // `new Encrypter('key')` is a constructor; `Crypto::encrypt($m, 'key')` and the like.
        if matches!(name.as_str(), "encryptwithpassword" | "decryptwithpassword")
            && call.first_child().and_then(plain_name).is_some_and(|n| n.ends_with("crypto"))
        {
            found.extend(call_args(call).nth(1).filter(|k| string_value(*k).is_some()));
        }
    }
    for key in found {
        cx.report(key, "the key is written in the code")
            .note("load it from the environment or a key store")
            .emit();
    }
}
