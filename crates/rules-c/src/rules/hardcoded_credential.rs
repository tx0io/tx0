use tx0_c::kind::{ASSIGN_EXPR, EQ, FIELD_EXPR, INIT_DECLARATOR, NAME_REF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{declarator_name, literal_string, unparen};

/// `const char *password = "hunter2";`: a secret in the source is in every copy of the
/// code and the binary, cannot be changed without a release, and is the same for every
/// installation. Read it from the environment, a file or a secret store.
///
/// The variable or field must be named for a password or secret, and the literal look like
/// one: at least four characters, without spaces, format directives or a trailing colon,
/// which prompts and labels have.
pub(crate) struct HardcodedCredential(RuleInfo);

impl HardcodedCredential {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-credential",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "a password or secret is written into the source as a string literal",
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
        let scopes = Scopes::of(cx);
        for kind in [INIT_DECLARATOR, ASSIGN_EXPR] {
            for node in cx.nodes_of(kind) {
                if node.child_token(EQ).is_none() {
                    continue;
                }
                let Some(value) = node.children().last().and_then(literal_string) else { continue };
                let name = if kind == INIT_DECLARATOR {
                    node.first_child().and_then(declarator_name)
                } else {
                    node.first_child().map(unparen).and_then(|t| match t.kind() {
                        k if k == NAME_REF => t.first_token(),
                        k if k == FIELD_EXPR => t.last_token(),
                        _ => None,
                    })
                };
                let Some(name) = name else { continue };
                let lower = String::from_utf8_lossy(name.text()).to_ascii_lowercase();
                let named =
                    ["password", "passwd", "secret", "apikey", "api_key", "private_key", "secret_key"]
                        .iter()
                        .any(|w| {
                            lower == *w
                                || lower.ends_with(&format!("_{w}"))
                                || lower.starts_with(&format!("{w}_")) && !lower.ends_with("_len")
                        });
                if !named {
                    continue;
                }
                let looks_secret = value.len() >= 4
                    && !value.iter().any(|c| c.is_ascii_whitespace() || *c == b'%' || *c == b'\\')
                    && !value.ends_with(b":")
                    && value.to_ascii_lowercase() != lower.as_bytes();
                if !looks_secret || !as_written(&scopes, node) {
                    continue;
                }
                let text = String::from_utf8_lossy(name.text()).into_owned();
                cx.report(node, format!("`{text}` is given a literal secret"))
                    .note("read secrets from the environment, a file or a secret store")
                    .emit();
            }
        }
    }
}
