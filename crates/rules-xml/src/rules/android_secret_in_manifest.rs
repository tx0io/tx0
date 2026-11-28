//! A `meta-data` entry in an Android manifest whose name says it holds a key or secret,
//! with the value written in. The value ships in the app, where anyone can read it
//! (CWE-798). Values filled in by the build, as `${mapsKey}`, and resources are left alone.

use tx0_rule::Context;

use super::{at_attr, is_manifest};
use crate::doc::{Doc, placeholder};

declare!(
    AndroidSecretInManifest,
    "android-secret-in-manifest",
    Recommended,
    ["security", "cwe-798"],
    "an Android manifest holds a secret in a meta-data value"
);

fn check(cx: &mut Context<'_>) {
    if !is_manifest(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (_, meta) in doc.named("meta-data") {
        let Some(name) = meta.value("android:name") else { continue };
        let lower = name.to_ascii_lowercase();
        if !(lower.contains("secret")
            || lower.contains("api_key")
            || lower.contains("apikey")
            || lower.contains("api.key")
            || lower.contains("token"))
        {
            continue;
        }
        let Some(value) = meta.value("android:value") else { continue };
        if value.len() >= 8 && !placeholder(value) && !value.starts_with('@') {
            at_attr(
                cx,
                &doc,
                meta,
                "android:value",
                format!("the value of `{name}` ships in the app for anyone to read"),
            );
        }
    }
}
