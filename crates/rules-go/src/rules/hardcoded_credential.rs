use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ASSIGN_STMT, CONST_SPEC, EXPR_LIST, IDENT, KEYED_ELEMENT, LITERAL, NAME, SELECTOR_EXPR, SHORT_VAR_DECL,
    STRING, VAR_SPEC,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{string_value, unparen};

/// `password := "hunter2"` or `Config{APIKey: "sk-..."}`: a credential in the source is
/// readable by everyone who can read the repository, its history and the built binary, and
/// changing it needs a new release. Credentials belong in the environment, a file outside
/// the repository or a secret store.
///
/// Reported are string literals of at least six characters that mix letters and digits,
/// without spaces, assigned to a
/// variable, constant or field, or given for a key of a composite literal, whose name
/// contains `password`, `passwd`, `secret`, `apikey`, `accesskey`, `privatekey` or `token`,
/// in any case and ignoring underscores. Values that look like placeholders, names of
/// environment variables, paths, URLs without credentials or format strings are left out.
/// Tests and examples often hold fake credentials, so the rule is strict.
pub(crate) struct HardcodedCredential(RuleInfo);

impl HardcodedCredential {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-credential",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-798"],
            "a password, secret or token is written into the source as a string literal",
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
        let mut found = Vec::new();
        for kind in [SHORT_VAR_DECL, ASSIGN_STMT] {
            for stmt in cx.nodes_of(kind) {
                let lists: Vec<_> = stmt.children().filter(|n| n.kind() == EXPR_LIST).collect();
                let [targets, values] = lists.as_slice() else { continue };
                for (target, value) in targets.children().zip(values.children()) {
                    let named = target.kind() == NAME || target.kind() == SELECTOR_EXPR;
                    if let Some(name) = target.last_token().filter(|_| named) {
                        found.push((name.text(), value));
                    }
                }
            }
        }
        for kind in [VAR_SPEC, CONST_SPEC] {
            for spec in cx.nodes_of(kind) {
                let Some(values) = spec.child(EXPR_LIST) else { continue };
                let names = spec.child_tokens().filter(|t| t.kind() == IDENT);
                for (name, value) in names.zip(values.children()) {
                    found.push((name.text(), value));
                }
            }
        }
        for element in cx.nodes_of(KEYED_ELEMENT) {
            let mut parts = element.children();
            let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
            if key.kind() == NAME {
                found.push((key.text(), value));
            }
        }
        for (name, value) in found {
            if !string_literal(value) || !credential_name(name) || !credential_value(value) {
                continue;
            }
            let name = String::from_utf8_lossy(name);
            cx.report(value, format!("`{name}` is given a credential written into the source"))
                .note(
                    "read credentials from the environment, a file outside the repository or a secret store",
                )
                .emit();
        }
    }
}

/// Words that mark a name as holding a credential.
const WORDS: [&str; 7] = ["accesskey", "apikey", "passwd", "password", "privatekey", "secret", "token"];

fn credential_name(name: &[u8]) -> bool {
    let lower = String::from_utf8_lossy(name).to_ascii_lowercase().replace('_', "");
    // Names about the credential rather than holding it.
    let about = [
        "file", "path", "env", "header", "name", "key_ref", "type", "url", "field", "prefix", "suffix",
        "length", "len", "flag", "param", "chars", "magic", "setting", "kind",
    ];
    WORDS.iter().any(|w| lower.contains(w)) && !about.iter().any(|a| lower.ends_with(a))
}

/// Whether a value is a string literal, the first thing [`credential_value`] asks.
fn string_literal(value: SyntaxNode<'_>) -> bool {
    let value = unparen(value);
    value.kind() == LITERAL && value.child_token(STRING).is_some()
}

/// Whether a value is a string literal that could be a real credential.
fn credential_value(value: SyntaxNode<'_>) -> bool {
    let value = unparen(value);
    let Some(token) = value.child_token(STRING).filter(|_| value.kind() == LITERAL) else { return false };
    let Some(text) = string_value(token.text()) else { return false };
    let text = String::from_utf8_lossy(&text);
    let lower = text.to_ascii_lowercase();
    let placeholder = [
        "xxx",
        "***",
        "<",
        "{",
        "$",
        "%",
        "changeme",
        "example",
        "dummy",
        "fake",
        "test",
        "secret",
        "password",
        "token",
        "redacted",
        "placeholder",
        "your",
    ]
    .iter()
    .any(|p| lower.contains(p));
    let shaped =
        text.len() >= 6 && !text.contains(char::is_whitespace) && !text.contains('/') && !text.contains('.');
    let identifier = text.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        || text.chars().all(|c| c.is_ascii_lowercase() || c == '-' || c == '_');
    // Credentials mix letters and digits; words and names of things rarely do.
    let mixed = text.chars().any(|c| c.is_ascii_digit()) && text.chars().any(|c| c.is_ascii_alphabetic());
    shaped && mixed && !placeholder && !identifier && !text.contains('\0')
}
