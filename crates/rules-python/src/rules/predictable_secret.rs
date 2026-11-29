use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, ATTRIBUTE_EXPR, CALL_EXPR, IDENT, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::{callee, callee_last};
use crate::scope::Scopes;

/// `token = random.choice(alphabet)`: the functions of `random` use a generator whose
/// next outputs can be computed from earlier ones, so tokens, passwords, keys and salts
/// made with it can be guessed (CWE-338). The `secrets` module draws from the operating
/// system's secure source.
///
/// Reported are calls of `random` functions in a value assigned to a name that contains
/// `token`, `password`, `secret`, `nonce`, `salt` or `otp`.
pub(crate) struct PredictableSecret(RuleInfo);

impl PredictableSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "predictable-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-338"],
            "a token, password or key is made with the predictable `random` module",
        ))
    }
}

impl Default for PredictableSecret {
    fn default() -> Self {
        Self::new()
    }
}

const WORDS: &[&str] = &["token", "password", "passwd", "secret", "nonce", "salt", "otp"];
const FUNCTIONS: &[&[u8]] = &[
    b"random",
    b"randint",
    b"randrange",
    b"choice",
    b"choices",
    b"sample",
    b"getrandbits",
    b"randbytes",
    b"shuffle",
];

impl Rule for PredictableSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let Some((target, value)) = crate::syntax::two_children(stmt) else { continue };
            let name = match target.kind() {
                k if k == NAME => target.first_token(),
                k if k == ATTRIBUTE_EXPR => target.child_token(IDENT),
                _ => None,
            };
            let Some(name) = name else { continue };
            let secret = name
                .text()
                .split(|b| *b == b'_')
                .any(|part| WORDS.iter().any(|w| part.eq_ignore_ascii_case(w.as_bytes())));
            if !secret {
                continue;
            }
            let calls = std::iter::once(value).chain(value.descendants()).filter(|n| n.kind() == CALL_EXPR);
            for call in calls {
                if !callee_last(call).is_some_and(|l| FUNCTIONS.contains(&l)) {
                    continue;
                }
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                let Some(function) = callee(scopes, call).filter(|q| q.starts_with("random.")) else {
                    continue;
                };
                let shown = String::from_utf8_lossy(name.text()).into_owned();
                cx.report(
                    call,
                    format!("`{shown}` is made with `{function}`, whose output can be predicted"),
                )
                .note("use the `secrets` module for values that must not be guessed")
                .emit();
                break;
            }
        }
    }
}
