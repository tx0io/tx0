use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, IDENT, LITERAL, NAME, PROPERTY_DECL, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{name_text, operation, string_value};

/// A secret in the source is in every copy of the repository and every build, and cannot be
/// changed without a release. Configuration, a secret store or environment variables keep it
/// out. Reported are string literals of at least four characters, without spaces, assigned to
/// or initializing a variable, field, property or named argument whose name says password,
/// secret or API key; values that look like placeholders or names of settings are left
/// alone.
pub(crate) struct HardcodedCredential(RuleInfo);

impl HardcodedCredential {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-credential",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "a password or secret is written in the code as a string literal",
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
        for decl in cx.nodes_of(VAR_DECLARATOR) {
            let Some(value) = decl.children().filter(|c| c.kind() != NAME).last() else { continue };
            check(cx, &name_text(decl), value);
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            let Some(target) = op.left.tokens().filter(|t| t.kind() == IDENT).last() else { continue };
            if op.operator == "=" {
                check(cx, &String::from_utf8_lossy(target.text()), op.right);
            }
        }
        for decl in cx.nodes_of(PROPERTY_DECL) {
            let Some(value) = decl.children().filter(|c| c.kind() == LITERAL).last() else { continue };
            check(cx, &name_text(decl), value);
        }
    }
}

fn check(cx: &mut Context<'_>, name: &str, value: SyntaxNode<'_>) {
    if !secret_name(name) {
        return;
    }
    let Some(text) = string_value(value) else { return };
    if text.len() < 4 || text.contains(' ') || placeholder(&text) {
        return;
    }
    cx.report(value, format!("`{name}` is set to a secret written in the code"))
        .note("read it from configuration or a secret store")
        .emit();
}

fn secret_name(name: &str) -> bool {
    // What the test below needs of the name, without a copy of it: most names have none.
    let bytes = name.as_bytes();
    let has = |word: &[u8]| bytes.windows(word.len()).any(|w| w.eq_ignore_ascii_case(word));
    let pwd = bytes.len() >= 3 && bytes[bytes.len() - 3..].eq_ignore_ascii_case(b"pwd");
    let needles: [&[u8]; 5] = [b"password", b"passwd", b"secret", b"apikey", b"api_key"];
    if !pwd && !needles.into_iter().any(has) {
        return false;
    }
    // The last word of the name says what it holds: `DbPassword` and `ClientSecret` are
    // secrets, `SecretsManagerUrl` and `PasswordField` are not.
    let words = words(name);
    let last = words.last().map_or("", String::as_str);
    let holds = matches!(last, "password" | "passwd" | "pwd" | "secret" | "apikey")
        || last == "key" && words.len() >= 2 && words[words.len() - 2] == "api";
    if !holds {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    let secret = lower.contains("password")
        || lower.contains("passwd")
        || lower.ends_with("pwd")
        || lower.contains("secret")
        || lower.contains("apikey")
        || lower.contains("api_key");
    // Names of settings and messages rather than values.
    let other = [
        "name",
        "key",
        "field",
        "path",
        "file",
        "label",
        "prompt",
        "message",
        "header",
        "policy",
        "format",
        "length",
        "regex",
        "pattern",
        "hash",
        "salt",
        "url",
        "uri",
        "type",
        "id",
        "parameter",
        "setting",
        "section",
        "claim",
        "property",
        "column",
        "error",
        "reset",
        "changed",
        "required",
        "expired",
        "hint",
        "provider",
        "store",
    ];
    secret
        && !other.iter().any(|o| {
            lower.ends_with(o) && !lower.ends_with("apikey")
                || lower.starts_with("is")
                || lower.starts_with("has")
        })
}

fn placeholder(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("password")
        || lower.contains("secret")
        || lower.contains("changeme")
        || lower.contains("example")
        || lower.contains("xxx")
        || lower.contains("***")
        || lower.starts_with('{')
        || lower.starts_with('$')
        || lower.starts_with('%')
        || lower.starts_with('(')
        || lower.starts_with('<')
        || lower.starts_with('[')
        || lower.contains("placeholder")
        || lower.contains("your")
        || lower.contains("dummy")
        || lower.contains("test")
        || text.chars().all(|c| c.is_ascii_uppercase() || c == '_')
}

/// The words of an identifier in lower case, split at case changes and underscores.
fn words(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut previous_lower = false;
    for c in name.chars() {
        if c == '_' || c == '-' {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            previous_lower = false;
            continue;
        }
        if c.is_ascii_uppercase() && previous_lower && !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
        previous_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        current.push(c.to_ascii_lowercase());
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}
