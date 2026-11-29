use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{ASSIGN_EXPR, CALL_EXPR, DECLARATOR, FUNCTION_DECL, METHOD, NAME, PROPERTY};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{callee, member, member_name_token, operation, recovered, token_str};

/// `const token = Math.random().toString(36).slice(2)`: `Math.random` is not meant for
/// secrets. Its output can be predicted from earlier values, so tokens, passwords, nonces
/// and session ids made from it can be guessed. `crypto.getRandomValues` and
/// `crypto.randomUUID` give values that cannot.
///
/// A call of the global `Math.random` is reported when the variable, property or
/// assignment target it goes into, or the function it is in, has a name with `token`,
/// `secret`, `password`, `nonce`, `salt`, `otp`, `session`, `apikey` or `csrf` in it,
/// ignoring case.
pub(crate) struct PredictableSecret(RuleInfo);

impl PredictableSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "predictable-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-338"],
            "`Math.random` produces a value that is named as a token, password or other secret",
        ))
    }
}

impl Default for PredictableSecret {
    fn default() -> Self {
        Self::new()
    }
}

const SECRET_WORDS: [&str; 9] =
    ["token", "secret", "password", "nonce", "salt", "otp", "session", "apikey", "csrf"];

fn secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase().replace(['_', '-'], "");
    SECRET_WORDS.iter().any(|w| lower.contains(w))
}

impl Rule for PredictableSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["random"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Only calls of `Math.random` are looked at.
        let text = cx.text();
        if !text.contains("random") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, "random")) = callee(call).and_then(member) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if scopes.global(object) != Some("Math") {
                continue;
            }
            let Some(name) = destination(call) else { continue };
            if !secret_name(&name) || recovered(call) {
                continue;
            }
            cx.report(call, format!("`{name}` is made with `Math.random`, whose values can be predicted"))
                .note("use `crypto.getRandomValues` or `crypto.randomUUID` for secrets")
                .emit();
        }
    }
}

/// The name of what a value ends up in: the nearest variable, property or assignment
/// target around it, or else the enclosing named function.
fn destination(expr: SyntaxNode<'_>) -> Option<String> {
    for ancestor in expr.ancestors() {
        let kind = ancestor.kind();
        if kind == DECLARATOR {
            return ancestor
                .first_child()
                .filter(|n| n.kind() == NAME)
                .map(|n| String::from_utf8_lossy(n.text()).into_owned());
        }
        if kind == PROPERTY {
            return member_name_token(ancestor).map(|t| token_str(t).to_owned());
        }
        if kind == ASSIGN_EXPR {
            let op = operation(ancestor)?;
            let target = op.left;
            return match member(target) {
                Some((_, name)) => Some(name.to_owned()),
                None => Some(String::from_utf8_lossy(target.text()).into_owned()),
            };
        }
        if kind == FUNCTION_DECL {
            return ancestor.child(NAME).map(|n| String::from_utf8_lossy(n.text()).into_owned());
        }
        if kind == METHOD {
            return member_name_token(ancestor).map(|t| token_str(t).to_owned());
        }
    }
    None
}
