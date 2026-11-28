use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, LIST_EXPR, NAME, TUPLE_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};
use crate::syntax::{string_value, unparen};

use super::info;

/// Password hashes must be slow and salted so that a leaked database cannot be reversed by
/// brute force. Django's MD5, SHA-1, unsalted and crypt hashers, `make_password` with such a
/// hasher, and Werkzeug's `generate_password_hash` with `plain`, `md5` or `sha1` are not.
pub(crate) struct WeakPasswordHasher(RuleInfo);

impl WeakPasswordHasher {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-password-hasher",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-916"],
            "new passwords are hashed with a fast or unsalted scheme such as MD5, or kept as they are",
        ))
    }
}

impl Default for WeakPasswordHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakPasswordHasher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if text.contains("PASSWORD_HASHERS") {
            for stmt in cx.nodes_of(ASSIGN_STMT) {
                let parts: Vec<_> = stmt.children().collect();
                let [target, value] = parts.as_slice() else { continue };
                if target.kind() != NAME || target.text() != b"PASSWORD_HASHERS" {
                    continue;
                }
                let value = unparen(*value);
                if value.kind() != LIST_EXPR && value.kind() != TUPLE_EXPR {
                    continue;
                }
                if let Some(first) =
                    value.first_child().filter(|f| string_value(*f).is_some_and(|v| weak_django(&v.value)))
                {
                    cx.report(first, "the first hasher, used for new passwords, is fast or unsalted").emit();
                }
            }
        }
        if !text.contains("make_password") && !text.contains("generate_password_hash") {
            return;
        }
        let mut scopes = None;
        let names = ["django.contrib.auth.hashers.make_password", "werkzeug.security.generate_password_hash"];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            let (position, key) = if name.ends_with("make_password") { (2, "hasher") } else { (1, "method") };
            let Some(method) = args.get(position, key) else { continue };
            let Some(value) = string_value(unparen(method)).map(|v| v.value) else { continue };
            let weak = matches!(
                value.as_slice(),
                b"md5" | b"sha1" | b"unsalted_md5" | b"unsalted_sha1" | b"crypt" | b"plain"
            ) || value.starts_with(b"md5")
                || value.starts_with(b"sha1");
            if weak {
                cx.report(method, "this stores passwords in plain text or with a fast hash").emit();
            }
        }
    }
}

/// Whether a Django hasher path names one of the fast or unsalted hashers.
fn weak_django(path: &[u8]) -> bool {
    let name = path.rsplit(|b| *b == b'.').next().unwrap_or(path);
    matches!(
        name,
        b"MD5PasswordHasher"
            | b"SHA1PasswordHasher"
            | b"UnsaltedMD5PasswordHasher"
            | b"UnsaltedSHA1PasswordHasher"
            | b"CryptPasswordHasher"
    )
}
