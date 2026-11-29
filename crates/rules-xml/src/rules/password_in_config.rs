//! A password or secret written in a configuration file: an element named `password`,
//! `secret` or the like with literal text, or a Spring `property` named so with a literal
//! `value`. Anyone with the repository can read it (CWE-798). Placeholders such as
//! `${db.password}` are left alone.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::{Doc, placeholder};

declare!(
    PasswordInConfig,
    "password-in-config",
    Recommended,
    ["security", "cwe-798"],
    "a configuration file holds a password in plain text"
);

pub(crate) fn secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        "password",
        "passwd",
        "secret",
        "apikey",
        "api-key",
        "api_key",
        "privatekey",
        "private-key",
        "accesskey",
        "access-key",
        "token",
    ]
    .iter()
    .any(|s| lower.ends_with(s) || lower == *s)
        && !lower.contains("file")
        && !lower.contains("path")
        && !lower.contains("policy")
        && !lower.contains("length")
}

/// Whether a value looks like a real secret rather than empty, a placeholder or a word
/// that stands for one.
pub(crate) fn literal_secret(value: &str) -> bool {
    let v = value.trim();
    v.len() >= 4
        && !placeholder(v)
        && !v.contains(' ')
        && !["changeit", "changeme", "password", "secret", "xxx", "****", "none", "null", "true", "false"]
            .contains(&v.to_ascii_lowercase().as_str())
        && !v.chars().all(|c| c == '*' || c == 'x' || c == 'X')
}

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    let mut found = Vec::new();
    for (index, element) in doc.elements.iter().enumerate() {
        let leaf = doc.children(index).next().is_none();
        if leaf && secret_name(element.local()) && literal_secret(&doc.text(index)) {
            found.push(index);
        }
        if element.local() == "property"
            && element.value("name").is_some_and(secret_name)
            && element.value("value").is_some_and(literal_secret)
        {
            found.push(index);
        }
    }
    for index in found {
        at_tag(
            cx,
            &doc,
            &doc.elements[index],
            "the password is written in the file; read it from the environment or a secret store",
        );
    }
}
