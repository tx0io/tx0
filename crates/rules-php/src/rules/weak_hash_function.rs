use tx0_rule::Context;

use crate::syntax::{calls, string_value};

rule! {
    /// `md5($data)`, `sha1($data)` or `hash('md5', $data)`: both algorithms have practical
    /// collisions, so they cannot vouch that data is unchanged or belongs to someone. For
    /// signatures and integrity use SHA-256 or better, with `hash_hmac` when a key is
    /// involved. Cache keys and checksums against accidents are fine, which is why the
    /// rule is in the strict set.
    WeakHashFunction,
    "weak-hash-function",
    Strict,
    Warning,
    ["security", "cwe-328"],
    "data is hashed with MD5 or SHA-1",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("md5") && !cx.text().contains("sha1") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx) {
        let algorithm = match call.name() {
            "md5" | "sha1" | "md5_file" | "sha1_file" => {
                Some(call.name().trim_end_matches("_file").to_owned())
            }
            "hash" | "hash_file" | "hash_init" => {
                call.arg(0).and_then(string_value).map(|s| s.to_ascii_lowercase())
            }
            _ => None,
        };
        if let Some(algorithm) = algorithm.filter(|a| a == "md5" || a == "sha1" || a == "md4") {
            found.push((call.node, algorithm));
        }
    }
    for (node, algorithm) in found {
        cx.report(node, format!("`{algorithm}` is broken for security purposes"))
            .note("use SHA-256 or better, with `hash_hmac` when a key is involved")
            .emit();
    }
}
