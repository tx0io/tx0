use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `val password = "hunter2"` puts the credential into the source, the history and every build,
/// where it cannot be rotated without a release. Credentials belong in configuration or a
/// secret store. Reported for properties and variables whose name says password, secret, token
/// or key for an API, initialized with a non-empty literal string that has no spaces; tests
/// often use such values on purpose.
pub(crate) struct HardcodedCredential(RuleInfo);

impl HardcodedCredential {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-credential",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "a password, secret or token is written in the code",
        ))
    }
}

impl Default for HardcodedCredential {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedCredential {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            let Some(name) = name_of(decl) else { continue };
            if !credential_name(name) {
                continue;
            }
            let Some(value) = initializer(decl) else { continue };
            let Some(literal) = string_value(unparen(value)) else { continue };
            if literal.len() < 4 || literal.contains(' ') || literal.contains('$') || placeholder(literal) {
                continue;
            }
            cx.report(value, format!("`{name}` holds a credential written in the code"))
                .note("read it from configuration or a secret store")
                .emit();
        }
    }
}

/// Whether a name says it holds a credential: `password`, `dbPassword`, `API_KEY`, `secretKey`,
/// `authToken`, but not `passwordField` or `tokenType`.
fn credential_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase().replace('_', "");
    ENDS.iter().any(|e| lower.ends_with(e)) || lower == "token" || lower == "pwd"
}

/// Values that are not secrets: placeholders and descriptions.
fn placeholder(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("password")
        || lower.contains("secret")
        || lower.contains("token")
        || lower.contains("xxx")
        || lower.contains("changeme")
        || lower.contains("example")
        || lower.contains("dummy")
        || lower.contains("test")
        || lower.starts_with('<')
        || lower.starts_with("{{")
        || value.chars().all(|c| c == '*' || c == '.')
}

const ENDS: [&str; 8] =
    ["password", "passwd", "secret", "apikey", "secretkey", "accesstoken", "authtoken", "privatekey"];
