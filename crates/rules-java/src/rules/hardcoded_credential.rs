use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, DECLARATOR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{calls_named, initializer, name_of, name_words, news_of, string_value};
use crate::scope::Scopes;
use crate::syntax::{Call, operation};
use crate::types::names_class;

/// `String password = "hunter2";` puts a credential into the source, where everyone who can
/// read the code or the compiled class can read it, and where it cannot be changed without
/// a new release.
///
/// Reported are string literals stored in a variable or field named after a password,
/// passphrase or secret (the words `password`, `passwd`, `pwd`, `passphrase`, `secret`),
/// and literals passed as the password of `DriverManager.getConnection`, `setPassword` or
/// `PasswordAuthentication`. Names that also say they hold a key, id, field, property, label, prompt, pattern and the like are left alone:
/// such constants usually hold the name of a setting, not its value. So are values that
/// cannot be a credential: empty or very short strings, values with spaces, placeholders
/// such as `${db.password}` or `<password>`, markers such as `dummy`, `changeme` or
/// `redacted`, addresses and paths, and values that only repeat the name, such as the key
/// `"password"` or `"db.password"`.
pub(crate) struct HardcodedCredential(RuleInfo);

impl HardcodedCredential {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-credential",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "a password or secret is written in the source as a string literal",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATOR, ASSIGN_EXPR, tx0_java::kind::METHOD_CALL, tx0_java::kind::NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for decl in cx.nodes_of(DECLARATOR) {
            let Some(name) = name_of(decl) else { continue };
            if !secret_name(name) {
                continue;
            }
            if let Some(value) = initializer(decl).filter(|v| credential(*v)) {
                found.push((value, name.to_owned()));
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.operator == "=") else { continue };
            let Some(target) = op.left.last_token() else { continue };
            let name = String::from_utf8_lossy(target.text()).into_owned();
            if secret_name(&name) && credential(op.right) {
                found.push((op.right, name));
            }
        }
        for (_, call) in calls_named(cx, &["getConnection", "setPassword"]) {
            let position = if call.named("getConnection") { 2 } else { 0 };
            let expected = if call.named("getConnection") { 3 } else { 1 };
            let driver = call.receiver.is_some_and(|r| names_class(&scopes, r, "java.sql.DriverManager"));
            if call.arg_count() != expected || (call.named("getConnection") && !driver) {
                continue;
            }
            if let Some(value) = call.arguments().nth(position).filter(|v| credential(*v)) {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                found.push((value, format!("the password of `{name}`")));
            }
        }
        for expr in news_of(cx, &["PasswordAuthentication"]) {
            let class = expr.child(tx0_java::kind::CLASS_TYPE).and_then(tx0_syntax::SyntaxNode::last_token);
            if class.is_none_or(|c| c.text() != b"PasswordAuthentication") {
                continue;
            }
            let password = expr.child(tx0_java::kind::ARG_LIST).and_then(|a| a.children().nth(1));
            let literal = password
                .and_then(Call::of)
                .filter(|c| c.named("toCharArray"))
                .and_then(|c| c.receiver)
                .filter(|r| credential(*r));
            if let Some(value) = literal {
                found.push((value, "the password of `PasswordAuthentication`".to_owned()));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        found.dedup_by_key(|(n, _)| n.text_range().start);
        for (value, name) in found {
            let shown = if name.starts_with("the ") { name } else { format!("`{name}`") };
            cx.report(value, format!("{shown} is written in the source"))
                .note("a credential read from the environment, a file outside the code or a secret store can be changed and kept private")
                .emit();
        }
    }
}

fn secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if !["pass", "pwd", "secret"].iter().any(|w| lower.contains(w)) {
        return false;
    }
    let words = name_words(name);
    if words.iter().any(|w| {
        matches!(
            w.as_str(),
            "key"
                | "property"
                | "prop"
                | "param"
                | "parameter"
                | "field"
                | "label"
                | "prompt"
                | "hint"
                | "pattern"
                | "regex"
                | "header"
                | "name"
                | "attribute"
                | "attr"
                | "message"
                | "msg"
                | "text"
                | "policy"
                | "file"
                | "path"
                | "type"
                | "mode"
                | "length"
                | "url"
                | "id"
        )
    }) {
        return false;
    }
    words.iter().any(|w| matches!(w.as_str(), "password" | "passwd" | "pwd" | "passphrase" | "secret"))
}

/// Whether an expression is a literal that could be a credential.
fn credential(expr: SyntaxNode<'_>) -> bool {
    let Some(value) = string_value(expr) else { return false };
    let lower = value.to_ascii_lowercase();
    let placeholder = value.contains("${")
        || value.starts_with('{')
        || value.starts_with('<')
        || value.starts_with('%')
        || value.starts_with('*')
        || value.contains(' ')
        || value.contains(['{', ':', '/']);
    let key = value.chars().all(|c| c.is_ascii_lowercase() || c == '.' || c == '_' || c == '-')
        && ["pass", "pwd", "secret"].iter().any(|w| lower.contains(w));
    let marker = ["redacted", "dummy", "unused", "placeholder", "masked", "changeme"]
        .iter()
        .any(|w| lower.contains(w));
    value.len() >= 4 && !placeholder && !key && !marker
}
