//! A hidden input whose name says it holds a password, secret or API key, with a value in
//! the markup. Hidden fields are only hidden from view; the secret is in the page source
//! (CWE-798). Tokens against request forgery, which are meant to be in the page, are left
//! alone.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    SecretInHiddenInput,
    "secret-in-hidden-input",
    Recommended,
    ["security", "cwe-798"],
    "a hidden form field holds a secret in the markup"
);

const SECRET: &[&str] = &[
    "password",
    "passwd",
    "secret",
    "apikey",
    "api_key",
    "api-key",
    "private_key",
    "privatekey",
    "access_key",
    "client_secret",
];
const BENIGN: &[&str] =
    &["csrf", "xsrf", "authenticity", "verification", "nonce", "_token", "confirm", "reset", "forgot"];

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, input) in doc.named("input") {
        if input.input_type().as_deref() != Some("hidden") {
            continue;
        }
        let Some(name) = input.lower("name") else { continue };
        let value = input.value("value").unwrap_or("");
        if value.len() < 4 || value.contains(['{', '$', '<', '%']) {
            continue;
        }
        if SECRET.iter().any(|s| name.contains(s)) && !BENIGN.iter().any(|b| name.contains(b)) {
            at_attr(
                cx,
                &doc,
                input,
                "value",
                format!("the hidden field `{name}` holds a secret in the page source"),
            );
        }
    }
}
