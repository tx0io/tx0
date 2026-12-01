use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ANN_ASSIGN_STMT, ASSIGN_STMT, ATTRIBUTE_EXPR, DICT_ENTRY, IDENT, KEYWORD_ARG, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{string_value, unparen};

/// `password = "hunter2"`: a password or secret key written in the source is known to
/// everyone who can read the repository, its history and every copy of it, and changing
/// it means changing the code (CWE-798). Read it from the environment or a secret store.
///
/// Reported are string literals assigned to a variable or attribute, with or without an
/// annotation as in the fields of a settings class, passed as a keyword
/// argument or given as the value of a dict key, whose name ends in `password`, `passwd`,
/// `secret_key`, `api_key`, `private_key` or `access_token`. Values that look like
/// placeholders or field names are left alone: passwords shorter than eight characters or
/// without a digit, keys and tokens shorter than sixteen characters or with fewer than two
/// digits, values with spaces, braces, `$` or `%`, values made of one repeated character,
/// and values that repeat the name.
pub(crate) struct HardcodedCredential(RuleInfo);

impl HardcodedCredential {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "hardcoded-credential",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "a password or secret key is written in the source",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for HardcodedCredential {
    fn default() -> Self {
        Self::new()
    }
}

const SUFFIXES: &[&str] =
    &["password", "passwd", "secret_key", "secretkey", "api_key", "apikey", "private_key", "access_token"];

impl Rule for HardcodedCredential {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT, ANN_ASSIGN_STMT, KEYWORD_ARG, DICT_ENTRY])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let assigned = cx.nodes_of(ASSIGN_STMT).filter_map(crate::syntax::two_children);
        // `SECRET_KEY: str = "..."`, as in the fields of a settings class: target, annotation, value.
        let annotated = cx.nodes_of(ANN_ASSIGN_STMT).filter_map(|stmt| {
            let parts: Vec<SyntaxNode<'_>> = stmt.children().collect();
            match parts.as_slice() {
                [target, _, value] => Some((*target, *value)),
                _ => None,
            }
        });
        let pairs: Vec<_> = assigned.chain(annotated).collect();
        for (target, value) in pairs {
            let name = match target.kind() {
                k if k == NAME => target.first_token(),
                k if k == ATTRIBUTE_EXPR => target.child_token(IDENT),
                _ => None,
            };
            if let Some(name) = name {
                Self::consider(cx, name.text(), value);
            }
        }
        for arg in cx.nodes_of(KEYWORD_ARG) {
            let Some(name) = arg.child_token(IDENT) else { continue };
            let Some(value) = arg.children().last() else { continue };
            Self::consider(cx, name.text(), value);
        }
        for entry in cx.nodes_of(DICT_ENTRY) {
            let mut parts = entry.children();
            let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
            let Some(key) = string_value(unparen(key)).filter(|k| !k.bytes) else { continue };
            Self::consider(cx, &key.value, value);
        }
    }
}

impl HardcodedCredential {
    fn consider(cx: &mut Context<'_>, name: &[u8], value: SyntaxNode<'_>) {
        let suffix = |s: &str| {
            name.len() >= s.len() && name[name.len() - s.len()..].eq_ignore_ascii_case(s.as_bytes())
        };
        if !SUFFIXES.iter().any(|s| suffix(s)) {
            return;
        }
        let lower = String::from_utf8_lossy(name).to_ascii_lowercase();
        let value = unparen(value);
        let Some(text) = string_value(value).filter(|v| !v.bytes) else { return };
        let Ok(text) = String::from_utf8(text.value) else { return };
        if !looks_real(&text, &lower) {
            return;
        }
        let shown = String::from_utf8_lossy(name).into_owned();
        cx.report(value, format!("`{shown}` is given a literal value"))
            .note("anyone who can read the code knows it; read it from the environment or a secret store")
            .emit();
    }
}

/// Whether a value looks like a real secret rather than a placeholder or a description.
fn looks_real(text: &str, name: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else { return false };
    let key = !(name.ends_with("password") || name.ends_with("passwd"));
    let digits = text.chars().filter(char::is_ascii_digit).count();
    text.len() >= if key { 16 } else { 8 }
        && digits >= if key { 2 } else { 1 }
        && text.chars().any(|c| c.is_alphabetic() || c.is_ascii_punctuation())
        && !chars.all(|c| c == first)
        && !text.chars().any(|c| c.is_whitespace() || "{}$%<>".contains(c))
        && !text.to_ascii_lowercase().contains(name)
        && !name.contains(&text.to_ascii_lowercase())
        && ![
            "password",
            "passwd",
            "secret",
            "changeme",
            "xxxx",
            "none",
            "null",
            "dummy",
            "example",
            "test",
            "wrong",
            "incorrect",
            "invalid",
        ]
        .iter()
        .any(|p| text.to_ascii_lowercase().contains(p))
}
