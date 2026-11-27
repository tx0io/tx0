use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, DECLARATOR, METHOD_CALL, METHOD_DECL, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::name;
use crate::scope::Scopes;
use crate::syntax::{Call, enclosing, is_body, operation};
use crate::types::{Type, names_class, type_of};

/// A token, password, salt or key drawn from `java.util.Random` or `Math.random()` can be
/// predicted: these generators have 48 bits of state, and a few outputs reveal all later
/// ones (CWE-330). `SecureRandom` draws values that cannot be guessed from earlier ones.
///
/// Reported are values of `Random` and `Math.random()` stored in a variable, or returned
/// from a method, whose name says it holds a secret: one that contains `token`, `password`,
/// `secret`, `salt`, `nonce`, `otp`, `apikey` or `sessionid`.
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

const SECRET_WORDS: [&str; 8] =
    ["token", "password", "secret", "salt", "nonce", "otp", "apikey", "sessionid"];

impl Rule for PredictableSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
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
                    && type_of(&scopes, receiver) == Some(Type::Class("java.util.Random")));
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
            let lower = named.to_ascii_lowercase().replace('_', "");
            return SECRET_WORDS.iter().any(|w| lower.contains(w)).then_some(named);
        }
        child = ancestor;
    }
    None
}
