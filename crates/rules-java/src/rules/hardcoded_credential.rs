use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::DECLARATOR;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::name;
use crate::scope::Scopes;
use crate::strings::literal;
use crate::syntax::calls_named;
use crate::types::names_class;

/// `String password = "hunter2";` puts a credential into the source: everyone who can read
/// the code or the compiled class can read it, it lands in every copy of the repository,
/// and changing it needs a new release (CWE-798). Credentials belong in configuration,
/// the environment or a secret store.
///
/// Reported are variables whose name says they hold a password or secret, initialized with
/// a string literal that looks like a value rather than a label, and the password argument
/// of `DriverManager.getConnection` given as a literal. Names that also say they hold a
/// key, field, property, parameter, label, prompt or pattern are left alone: such constants
/// usually hold the name of a setting, not its value.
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

const SECRET: [&str; 5] = ["password", "passwd", "pwd", "secret", "credential"];

const NOT_A_VALUE: [&str; 20] = [
    "key",
    "field",
    "prop",
    "param",
    "label",
    "prompt",
    "pattern",
    "regex",
    "name",
    "message",
    "header",
    "path",
    "file",
    "url",
    "type",
    "attr",
    "setting",
    "env",
    "hint",
    "placeholder",
];

impl Rule for HardcodedCredential {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found: Vec<SyntaxNode<'_>> = Vec::new();
        for declarator in cx.nodes_of(DECLARATOR) {
            let Some(named) = name(declarator).map(|n| String::from_utf8_lossy(n).to_ascii_lowercase())
            else {
                continue;
            };
            if !SECRET.iter().any(|s| named.contains(s)) || NOT_A_VALUE.iter().any(|s| named.contains(s)) {
                continue;
            }
            let Some(init) =
                declarator.children().last().filter(|_| declarator.child_token(tx0_java::kind::EQ).is_some())
            else {
                continue;
            };
            if literal(init).is_some_and(|v| looks_like_value(&v)) {
                found.push(init);
            }
        }
        for (_, call) in calls_named(cx, &["getConnection"]) {
            let driver = call.receiver.is_some_and(|r| names_class(&scopes, r, "java.sql.DriverManager"));
            if driver && call.named("getConnection") && call.arg_count() == 3 {
                let Some(password) = call.arguments().nth(2) else { continue };
                if literal(password).is_some_and(|v| !v.is_empty()) {
                    found.push(password);
                }
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for value in found {
            cx.report(value, "a credential is written into the source")
                .note("read it from configuration, the environment or a secret store")
                .emit();
        }
    }
}

/// Whether a literal looks like a credential rather than a label or a setting's name: at
/// least four characters, no spaces, no placeholders, and not just a word that names the
/// thing itself.
fn looks_like_value(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    value.chars().count() >= 4
        && !value.chars().any(char::is_whitespace)
        && !value.contains("${")
        && !value.contains('{')
        && !value.starts_with('%')
        && !SECRET.iter().any(|s| lower.contains(s))
        && !lower.contains("changeme")
        && !lower.contains('.')
        && !lower.contains(':')
        && !lower.contains('/')
}
