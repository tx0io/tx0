use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{ASSIGN_EXPR, BINARY_EXPR, DECLARATOR, NAME, PROPERTY, PROPERTY_DECL};

use super::{calls, info};
use crate::syntax::{member_name_token, operation};

/// A password, API key or client secret written into the source is known to everyone who
/// can read the repository, its history or a build, and changing it means changing code.
/// Configuration or a secret store keeps it out.
///
/// A finding needs both a name and a value. The name of the variable, property or field
/// that receives the literal, or that it is compared with, must end in a word for a secret:
/// `password`, `passwd`, `passphrase`, `secret`, `apiKey`, `accessKey`, `privateKey`,
/// `clientSecret` or `authToken`, in any case style, so that `dbPassword` counts and
/// `passwordLabel` does not. The value must look like a secret: at least six characters,
/// no spaces, digits or symbols mixed in, and not a placeholder such as `changeme` or
/// `<password>`, an interpolation, the name of an environment variable or a dotted
/// configuration key.
pub(crate) struct HardcodedCredential(RuleInfo);

impl HardcodedCredential {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-credential",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "a password, API key or other secret is written into the source as a literal",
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
        for declarator in cx.nodes_of(DECLARATOR) {
            let Some(name) = declarator.first_child().filter(|n| n.kind() == NAME) else { continue };
            found.extend(pair(name.text(), declarator.children().last().filter(|v| *v != name)));
        }
        let members: Vec<_> = cx.nodes_of(PROPERTY).chain(cx.nodes_of(PROPERTY_DECL)).collect();
        for member in members {
            let Some(name) = member_name_token(member) else { continue };
            let text = name.text();
            let unquoted = if text.len() >= 2 && (text[0] == b'"' || text[0] == b'\'') {
                &text[1..text.len() - 1]
            } else {
                text
            };
            let value = member.children().last().filter(|v| v.first_token() != Some(name));
            found.extend(pair(unquoted, value));
        }
        for assignment in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assignment).filter(|op| op.operator == "=") else { continue };
            // Most values are not strings, which is cheaper to see than the name.
            if calls::string(op.right).is_none() {
                continue;
            }
            let Some(name) = calls::path(op.left).and_then(|p| p.last().copied()) else { continue };
            found.extend(pair(name, Some(op.right)));
        }
        for comparison in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(comparison).filter(|op| op.operator == "===" || op.operator == "==")
            else {
                continue;
            };
            for (side, other) in [(op.left, op.right), (op.right, op.left)] {
                if calls::string(other).is_none() {
                    continue;
                }
                if let Some(name) = calls::path(side).and_then(|p| p.last().copied()) {
                    found.extend(pair(name, Some(other)));
                }
            }
        }
        found.sort_by_key(|n| n.id().0);
        found.dedup();
        for value in found {
            cx.report(value, "this literal looks like a secret written into the source").emit();
        }
    }
}

/// The value node when `name` is named for a secret and `value` is a literal that looks
/// like one.
fn pair<'a>(name: &[u8], value: Option<SyntaxNode<'a>>) -> Option<SyntaxNode<'a>> {
    let value = value?;
    let text = calls::string(value)?;
    (names_secret(name) && looks_secret(&text)).then_some(value)
}

/// The words of an identifier in lower case, split at case changes, `_`, `-` and digits.
fn words(name: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut previous_lower = false;
    for &b in name {
        let c = b as char;
        if !c.is_ascii_alphabetic() {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            previous_lower = false;
            continue;
        }
        if c.is_ascii_uppercase() && previous_lower && !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
        previous_lower = c.is_ascii_lowercase();
        current.push(c.to_ascii_lowercase());
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Whether an identifier ends in a word for a secret.
fn names_secret(name: &[u8]) -> bool {
    let words = words(name);
    let Some(last) = words.last() else { return false };
    let previous = words.len().checked_sub(2).and_then(|i| words.get(i)).map(String::as_str);
    match last.as_str() {
        "password" | "passwd" | "passphrase" | "secret" | "apikey" | "clientsecret" => true,
        "key" => matches!(previous, Some("api" | "access" | "private" | "secret")),
        "token" => matches!(previous, Some("auth" | "access" | "api" | "bearer" | "refresh")),
        _ => false,
    }
}

/// Whether a string looks like a secret rather than a label, a placeholder or a key.
fn looks_secret(value: &str) -> bool {
    if value.chars().count() < 6 || value.chars().any(char::is_whitespace) {
        return false;
    }
    if value.starts_with(['$', '{', '<', '%', ':', '/', '#']) || value.contains("${") || value.contains("://")
    {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    let placeholders = [
        "your",
        "example",
        "placeholder",
        "xxx",
        "***",
        "changeme",
        "change_me",
        "dummy",
        "fake",
        "sample",
        "redacted",
        "password",
        "secret",
        "token",
        "todo",
        "test",
        "mock",
    ];
    if placeholders.iter().any(|p| lower.contains(p)) {
        return false;
    }
    let first = value.chars().next().unwrap_or(' ');
    if value.chars().all(|c| c == first) {
        return false;
    }
    // Words alone, as `sandbox.allowAccess` or `API_KEY`, are names of settings or
    // variables; a secret mixes in digits or symbols.
    let env_name = value.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && value.contains('_');
    value.chars().any(|c| c.is_ascii_digit() || (c.is_ascii_punctuation() && !matches!(c, '.' | '-' | '_')))
        && !env_name
}
