use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ARRAY_ELEMENT, ASSIGN_EXPR, CONST_ITEM, EQ, FAT_ARROW, NAME, PROPERTY_ITEM};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{calls, snippet, string_value};

/// `$password = 'hunter2'`, `define('DB_PASSWORD', 's3cret')`, `'api_key' => 'sk_...'`: a
/// password or key written in the source is readable by everyone who can read the code or
/// its history, and changing it means changing the code. Read it from the environment or
/// a secrets store. Placeholders such as empty strings, `'changeme'`, values with spaces
/// and values that are names of other things, such as `'FTP_PASS'`, and test code, are
/// left alone.
pub(crate) struct HardcodedCredential(RuleInfo);

impl HardcodedCredential {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-credential",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "a password or secret key is written into the source as a literal",
        ))
    }
}

/// Whether a name is that of a credential: a password or a secret key, not a token type
/// or a field label.
fn credential_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase().replace(['-', ' '], "_");
    let lower = lower.trim_start_matches('$');
    let words = [
        "password",
        "passwd",
        "pwd",
        "secret",
        "api_key",
        "apikey",
        "secret_key",
        "private_key",
        "auth_token",
        "access_token",
    ];
    words.iter().any(|w| {
        lower == *w
            || lower.strip_suffix(w).is_some_and(|rest| rest.ends_with('_'))
            || lower.strip_prefix(w).is_some_and(|rest| rest.starts_with('_')) && !lower.contains("field")
    }) && ![
        "reset",
        "error",
        "type",
        "confirm",
        "label",
        "field",
        "placeholder",
        "hint",
        "length",
        "policy",
        "message",
        "path",
        "name",
        "url",
    ]
    .iter()
    .any(|w| lower.contains(w))
}

/// Whether a literal looks like a real secret rather than a placeholder.
fn looks_secret(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let identifier = value.chars().all(|c| c.is_ascii_alphabetic() || c == '_' || c == '-' || c == '.');
    value.len() >= 4
        && !identifier
        && !value.contains(' ')
        && !value.contains(['[', ']', '@', '/'])
        && !value.starts_with('%')
        && !value.starts_with('{')
        && !value.starts_with('<')
        && !value.starts_with('$')
        && ![
            "changeme",
            "change_me",
            "password",
            "secret",
            "xxx",
            "your",
            "example",
            "dummy",
            "test",
            "here",
            "null",
            "***",
            "placeholder",
            "foo",
            "bar",
        ]
        .iter()
        .any(|w| lower.contains(w))
}

impl Rule for HardcodedCredential {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path().to_ascii_lowercase();
        if path.contains("test") || path.contains("fixture") || path.contains("sample") {
            return;
        }
        // Translation files hold the word for "password", as `'password' => 'Lösenord'`.
        let translations = ["/lang/", "/translations/", "/locale/", "/locales/", "/i18n/", "/languages/"];
        if path.starts_with("lang/") || translations.iter().any(|d| path.contains(d)) {
            return;
        }
        let mut found: Vec<(SyntaxNode<'_>, String)> = Vec::new();
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            if assign.child_tokens().next().is_none_or(|t| t.kind() != EQ) {
                continue;
            }
            let mut parts = assign.children();
            let (Some(target), Some(value)) = (parts.next(), parts.next()) else { continue };
            // The value is the cheaper test: most assignments are not of a string.
            if !string_value(value).is_some_and(|v| looks_secret(&v)) {
                continue;
            }
            let name = snippet(target);
            let short = name
                .rsplit(['>', '[', ':'])
                .next()
                .unwrap_or(&name)
                .trim_matches(['\'', '"', ']', '$'])
                .to_owned();
            if credential_name(&short) {
                found.push((assign, short));
            }
        }
        for element in cx.nodes_of(ARRAY_ELEMENT) {
            if element.child_token(FAT_ARROW).is_none() {
                continue;
            }
            let mut parts = element.children();
            let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
            if let Some(name) = string_value(key).filter(|k| credential_name(k))
                && string_value(value).is_some_and(|v| looks_secret(&v))
            {
                found.push((element, name));
            }
        }
        let items: Vec<_> = [CONST_ITEM, PROPERTY_ITEM].into_iter().flat_map(|k| cx.nodes_of(k)).collect();
        for item in items {
            let Some(name) = item.child(NAME).or_else(|| item.first_child()) else { continue };
            let name = String::from_utf8_lossy(name.text()).trim_start_matches('$').to_owned();
            let value = item.children().nth(1);
            if credential_name(&name) && value.and_then(string_value).is_some_and(|v| looks_secret(&v)) {
                found.push((item, name));
            }
        }
        for call in calls(cx).filter(|c| c.name() == "define") {
            let (Some(name), Some(value)) = (call.arg(0).and_then(string_value), call.arg(1)) else {
                continue;
            };
            if credential_name(&name) && string_value(value).is_some_and(|v| looks_secret(&v)) {
                found.push((call.node, name));
            }
        }
        for (node, name) in found {
            cx.report(node, format!("`{name}` is set to a literal secret"))
                .note("anyone who can read the code can read it; load it from the environment or a secrets store")
                .emit();
        }
    }
}
