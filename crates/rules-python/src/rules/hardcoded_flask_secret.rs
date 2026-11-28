use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, ATTRIBUTE_EXPR, CALL_EXPR, IDENT, SUBSCRIPT_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::api::{imports_from, keyword, method_call};
use crate::syntax::{string_value, unparen};

use super::info;

/// Flask signs session cookies with `SECRET_KEY`; anyone who reads the key from the source or
/// its history can forge sessions. The key is read from the environment or a secrets store
/// instead. Checked are `app.secret_key = "..."`, `app.config["SECRET_KEY"] = "..."` and
/// `app.config.update(SECRET_KEY="...")` with a non-empty literal, in files that import Flask.
pub(crate) struct HardcodedFlaskSecret(RuleInfo);

impl HardcodedFlaskSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-flask-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "a Flask application's secret key is written in the source",
        ))
    }
}

impl Default for HardcodedFlaskSecret {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedFlaskSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("ecret") || !imports_from(cx, "flask") {
            return;
        }
        let mut found: Vec<SyntaxNode<'_>> = Vec::new();
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let parts: Vec<_> = stmt.children().collect();
            let [target, value] = parts.as_slice() else { continue };
            let secret = match target.kind() {
                k if k == ATTRIBUTE_EXPR => {
                    target.child_token(IDENT).is_some_and(|t| t.text() == b"secret_key")
                }
                k if k == SUBSCRIPT_EXPR => {
                    target.first_child().is_some_and(|b| b.text().ends_with(b"config"))
                        && target
                            .children()
                            .nth(1)
                            .is_some_and(|k| literal_text(k) == Some(b"SECRET_KEY".to_vec()))
                }
                _ => false,
            };
            if secret && literal_text(*value).is_some_and(|v| !v.is_empty()) {
                found.push(*value);
            }
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(method_call(call), Some((_, b"update"))) {
                continue;
            }
            if let Some(value) =
                keyword(call, b"SECRET_KEY").filter(|v| literal_text(*v).is_some_and(|t| !t.is_empty()))
            {
                found.push(value);
            }
        }
        for value in found {
            cx.report(value, "the session signing key is written in the source").emit();
        }
    }
}

/// The value of a plain string literal.
fn literal_text(expr: SyntaxNode<'_>) -> Option<Vec<u8>> {
    string_value(unparen(expr)).map(|v| v.value)
}
