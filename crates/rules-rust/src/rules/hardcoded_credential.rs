use tx0_rule::Context;
use tx0_rust::kind::{
    ASSIGN_EXPR, CONST, FIELD_EXPR, IDENT, IDENT_PAT, LET_STMT, NAME, RECORD_EXPR_FIELD, STATIC,
};
use tx0_syntax::SyntaxNode;

use crate::syntax::{in_test, operation, string_literal};

declare! {
    /// A password, token or key written into the source is visible to everyone who can
    /// read the code or the binary, and cannot be changed without a release (CWE-798).
    /// Secrets belong in the environment, a configuration file outside the repository, or
    /// a secret store.
    ///
    /// Reported for a non-empty string literal assigned to a binding, constant, static or
    /// field whose name says it holds a secret, outside tests. Values that look like
    /// placeholders, as `"changeme"` or `"<token>"`, names of environment variables, and
    /// values with spaces, which are messages, are left alone.
    HardcodedCredential, "hardcoded-credential", Recommended, Warning, ["security", "cwe-798"],
    "a secret such as a password or token is written into the source"
}

const SECRET_WORDS: [&str; 10] = [
    "password",
    "passwd",
    "pwd",
    "secret",
    "token",
    "apikey",
    "api_key",
    "private_key",
    "access_key",
    "credential",
];

fn secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    SECRET_WORDS.iter().any(|w| lower.contains(w))
        && ![
            "_url", "_path", "_file", "_env", "_var", "_name", "_len", "_field", "_header", "_key_id",
            "_kind", "_type",
        ]
        .iter()
        .any(|suffix| lower.ends_with(suffix))
        && !lower.starts_with("no_")
}

fn secret_value(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    value.len() >= 4
        && !value.contains(' ')
        && !value.contains('{')
        && !value.contains('<')
        && !value.starts_with('$')
        && !(value.bytes().all(|b| b.is_ascii_uppercase() || b == b'_' || b.is_ascii_digit()))
        && ![
            "changeme",
            "password",
            "secret",
            "example",
            "dummy",
            "test",
            "xxx",
            "placeholder",
            "redacted",
            "token",
        ]
        .iter()
        .any(|p| lower.contains(p))
}

impl HardcodedCredential {
    fn run(cx: &mut Context<'_>) {
        let mut found: Vec<(SyntaxNode<'_>, String)> = Vec::new();
        for kind in [CONST, STATIC] {
            for item in cx.nodes_of(kind) {
                if let (Some(name), Some(value)) = (item.child(NAME), item.children().last()) {
                    found.push((value, String::from_utf8_lossy(name.text()).into_owned()));
                }
            }
        }
        for statement in cx.nodes_of(LET_STMT) {
            let Some(pattern) = statement.first_child().filter(|p| p.kind() == IDENT_PAT) else { continue };
            if let (Some(name), Some(value)) = (pattern.child(NAME), statement.children().last()) {
                found.push((value, String::from_utf8_lossy(name.text()).into_owned()));
            }
        }
        for field in cx.nodes_of(RECORD_EXPR_FIELD) {
            if let (Some(name), Some(value)) = (field.child(NAME), field.children().last()) {
                found.push((value, String::from_utf8_lossy(name.text()).into_owned()));
            }
        }
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.left.kind() == FIELD_EXPR
                && let Some(name) = op.left.child_token(IDENT)
            {
                found.push((op.right, String::from_utf8_lossy(name.text()).into_owned()));
            }
        }
        for (value, name) in found {
            let Some(text) = string_literal(value) else { continue };
            if secret_name(&name) && secret_value(text) && !in_test(cx, value) {
                cx.report(value, format!("`{name}` is set to a secret written in the source"))
                    .note("read it from the environment or a secret store")
                    .emit();
            }
        }
    }
}
