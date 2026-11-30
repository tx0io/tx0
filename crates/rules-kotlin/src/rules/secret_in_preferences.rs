use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// `SharedPreferences` are stored as a plain XML file in the app's data directory. A
/// password, access token or API key put there can be read from a device backup, by
/// anything with root access, or by the app itself after a path traversal bug (CWE-312).
/// The Android keystore, or preferences encrypted with a key held there, keep the secret
/// unreadable at rest.
///
/// Reported for `putString` on a preferences editor (in `edit { }`, on `edit()` or on a
/// variable named as an editor) with a key, written as a string or a constant initialized
/// with one, that names a password, secret, private or API key, or an access, refresh or
/// authentication token, in a file that does not use `EncryptedSharedPreferences`. Push
/// and registration tokens, which are not secrets, keys of secrets stored encrypted, tests
/// and files that import nothing from Android are left alone.
pub(crate) struct SecretInPreferences(RuleInfo);

impl SecretInPreferences {
    pub(crate) fn new() -> Self {
        Self(info(
            "secret-in-shared-preferences",
            Tier::Recommended,
            Level::Warning,
            &["security", "android", "cwe-312"],
            "a password, token or key is stored in plain `SharedPreferences`",
        ))
    }
}

impl Default for SecretInPreferences {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SecretInPreferences {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("putString") || cx.text_has("EncryptedSharedPreferences") {
            return;
        }
        let imports = Imports::of(cx);
        if !imports.uses_package("android") && !imports.uses_package("androidx") {
            return;
        }
        if cx.in_test_file() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls_named(cx, &["putString"]) {
            if call.arg_count() != 2 || !on_editor(call) {
                continue;
            }
            let Some(key) = call.arg(0, "key") else { continue };
            let Some(written) = key_text(&scopes, key) else { continue };
            if !secret_key(&written) {
                continue;
            }
            cx.report(call.node, format!("the secret `{written}` is stored in plain preferences"))
                .note("keep it in the Android keystore, or in preferences encrypted with a key held there")
                .emit();
        }
    }
}

/// The text of a key: a string literal, or a `val` initialized with one.
fn key_text(scopes: &Scopes<'_>, key: SyntaxNode<'_>) -> Option<String> {
    let key = unparen(key);
    if let Some(value) = string_value(key) {
        return Some(value.to_owned());
    }
    if key.kind() != NAME_REF {
        return None;
    }
    let var = scopes.var_of(key)?;
    if var.mutable {
        return None;
    }
    string_value(unparen(initializer(scopes.node(var.decl))?)).map(str::to_owned)
}

/// Whether a key names a secret.
fn secret_key(key: &str) -> bool {
    let flat: String =
        key.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    if [
        "fcm",
        "push",
        "firebase",
        "registration",
        "device",
        "notification",
        "gcm",
        "messaging",
        "hint",
        "csrf",
    ]
    .iter()
    .any(|w| flat.contains(w))
    {
        return false;
    }
    // A secret stored encrypted, as `encrypted_secret`, is what the rule asks for.
    if flat.contains("encrypted") && !flat.contains("unencrypted") || flat.contains("sealed") {
        return false;
    }
    ["password", "passwd", "secret", "apikey", "accesstoken", "refreshtoken", "authtoken", "credential"]
        .iter()
        .any(|w| flat.contains(w))
        || flat.ends_with("token")
}

/// Whether `putString` is called on a preferences editor: in the lambda of `edit { }`, on
/// `edit()`, or on a variable named as an editor.
fn on_editor(call: Call<'_>) -> bool {
    match call.receiver().map(unparen) {
        None => call
            .node
            .ancestors()
            .filter(|a| a.kind() == LAMBDA_EXPR)
            .find_map(call_of_lambda)
            .is_some_and(|c| c.name() == Some("edit")),
        Some(receiver) => {
            let written = text(receiver).to_ascii_lowercase();
            written.contains("edit()") || written.ends_with("editor")
        }
    }
}
