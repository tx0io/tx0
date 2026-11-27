use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, CLASS_TYPE, DECLARATOR, METHOD_DECL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{calls_named, enclosing_code, name_of, name_words, news_of, receiver_is};
use crate::scope::Scopes;
use crate::syntax::operation;

/// `java.util.Random`, `Math.random()` and `ThreadLocalRandom` produce numbers that can be
/// predicted from a few earlier outputs. Used for a password, token, salt, nonce or session
/// id, they let an attacker guess the next one.
///
/// A generator is taken to make a secret when the variable it is stored in, the method it
/// is used in or the variable its result is assigned to is named after one, by the words
/// password, secret, token, salt, nonce, otp, csrf, iv, session id or api key.
pub(crate) struct PredictableSecret(RuleInfo);

impl PredictableSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "predictable-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-330"],
            "a password, token or salt comes from a random generator that can be predicted",
        ))
    }
}

impl Default for PredictableSecret {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PredictableSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in news_of(cx, &["Random"]) {
            let class = expr.child(CLASS_TYPE).and_then(tx0_syntax::SyntaxNode::last_token);
            if class.is_some_and(|c| c.text() == b"Random") && !scopes.declares_type(b"Random") {
                found.push((expr, "java.util.Random"));
            }
        }
        for (node, call) in calls_named(cx, &["random", "current"]) {
            if call.named("random") && receiver_is(&scopes, &call, "Math") {
                found.push((node, "Math.random()"));
            } else if call.named("current") && receiver_is(&scopes, &call, "ThreadLocalRandom") {
                found.push((node, "ThreadLocalRandom"));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, generator) in found {
            let Some(name) = secret_name(node) else { continue };
            cx.report(node, format!("`{generator}` is used for `{name}`, which reads like a secret"))
                .note("`java.security.SecureRandom` gives values that cannot be predicted")
                .emit();
        }
    }
}

/// The name that makes a use look like a secret: of the variable the generator or its
/// result is stored in, or of the method around it.
fn secret_name(node: SyntaxNode<'_>) -> Option<String> {
    let mut names = Vec::new();
    for a in node.ancestors().take_while(|a| a.kind() != METHOD_DECL) {
        if a.kind() == DECLARATOR {
            names.extend(name_of(a).map(str::to_owned));
            break;
        }
        if a.kind() == ASSIGN_EXPR
            && let Some(op) = operation(a)
        {
            let target = op.left.last_token().map(|t| String::from_utf8_lossy(t.text()).into_owned());
            names.extend(target);
            break;
        }
    }
    if let Some(method) = enclosing_code(node).filter(|m| m.kind() == METHOD_DECL) {
        names.extend(name_of(method).map(str::to_owned));
    }
    names.into_iter().find(|n| secret_words(n))
}

fn secret_words(name: &str) -> bool {
    let words = name_words(name);
    let single =
        ["password", "passwd", "pwd", "passphrase", "secret", "token", "salt", "nonce", "otp", "csrf", "iv"];
    words.iter().any(|w| single.contains(&w.as_str()))
        || words.windows(2).any(|p| {
            (p[0] == "session" && p[1] == "id")
                || (p[0] == "api" && p[1] == "key")
                || (p[0] == "secret" && p[1] == "key")
        })
}
