use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, DECLARATOR, METHOD_CALL, METHOD_DECL, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::name_words;
use crate::decl::name;
use crate::scope::Scopes;
use crate::syntax::{Call, enclosing, is_body, operation, unparen};
use crate::types::{Type, names_class, type_of};

/// A token, password, salt or key drawn from `java.util.Random` or `Math.random()` can be
/// predicted: these generators have 48 bits of state, and a few outputs reveal all later
/// ones (CWE-330). `SecureRandom` draws values that cannot be guessed from earlier ones.
///
/// Reported are values of `Random` and `Math.random()` stored in a variable, or returned
/// from a method, whose name says it holds a secret: one with the word `token`, `password`,
/// `passphrase`, `secret`, `salt`, `nonce`, `otp` or `csrf`, or `api key`, `secret key` or
/// `session id`. `ThreadLocalRandom` counts as `Random`.
pub(crate) struct PredictableSecret(RuleInfo);

impl PredictableSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "predictable-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-330", "cwe-338"],
            "a secret such as a token or salt comes from a generator whose output can be predicted",
        ))
    }
}

impl Default for PredictableSecret {
    fn default() -> Self {
        Self::new()
    }
}

/// Words of a name that say it holds a secret, alone or as a pair.
const SECRET_WORDS: [&str; 10] =
    ["token", "password", "passwd", "passphrase", "secret", "salt", "nonce", "otp", "csrf", "apikey"];
const SECRET_PAIRS: [(&str, &str); 3] = [("session", "id"), ("api", "key"), ("secret", "key")];

impl Rule for PredictableSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL]).text(&["andom"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // `Math.random` and `java.util.Random` are both spelled out in the file.
        if !cx.text().contains("andom") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            let Some(receiver) = call.receiver else { continue };
            let weak = (call.named("random") && names_class(&scopes, receiver, "java.lang.Math"))
                || (String::from_utf8_lossy(call.name.text()).starts_with("next")
                    && (type_of(&scopes, receiver) == Some(Type::Class("java.util.Random"))
                        || thread_local_random(&scopes, receiver)));
            if !weak {
                continue;
            }
            let Some(holder) = destination(expr) else { continue };
            cx.report(expr, format!("`{holder}` gets a value that can be predicted"))
                .note("`SecureRandom` produces values that cannot be guessed from earlier ones")
                .emit();
        }
    }
}

/// The name of the variable or method a value ends up in, if it names a secret.
fn destination(expr: SyntaxNode<'_>) -> Option<String> {
    let mut child = expr;
    for ancestor in enclosing(expr) {
        let named = match ancestor.kind() {
            k if k == DECLARATOR => name(ancestor).map(|n| String::from_utf8_lossy(n).into_owned()),
            k if k == ASSIGN_EXPR => operation(ancestor)
                .filter(|op| op.right == child || op.right.descendants().any(|d| d == expr))
                .and_then(|op| op.left.last_token())
                .map(|t| String::from_utf8_lossy(t.text()).into_owned()),
            k if k == RETURN_STMT => ancestor
                .ancestors()
                .take_while(|a| !is_body(*a))
                .find(|a| a.kind() == METHOD_DECL)
                .and_then(name)
                .map(|n| String::from_utf8_lossy(n).into_owned()),
            _ => None,
        };
        if let Some(named) = named {
            let words = name_words(&named);
            let secret = words.iter().any(|w| SECRET_WORDS.contains(&w.as_str()))
                || words.windows(2).any(|p| SECRET_PAIRS.contains(&(p[0].as_str(), p[1].as_str())));
            return secret.then_some(named);
        }
        child = ancestor;
    }
    None
}

/// Whether an expression is `ThreadLocalRandom.current()`.
fn thread_local_random(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == METHOD_CALL
        && Call::of(expr).is_some_and(|c| {
            c.named("current")
                && c.receiver
                    .is_some_and(|r| names_class(scopes, r, "java.util.concurrent.ThreadLocalRandom"))
        })
}
