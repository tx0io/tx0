use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ASSIGN_STMT, CALL_EXPR, EXPR_LIST, FUNC_DECL, IDENT, KEYED_ELEMENT, NAME, RETURN_STMT, SELECTOR_EXPR,
    SHORT_VAR_DECL, VAR_SPEC,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `token := rand.Int63()` with `math/rand`: the generators of `math/rand` and
/// `math/rand/v2` are fast and statistically fine, but not built to resist prediction, so
/// someone who sees some outputs can work out the others. Secrets come from `crypto/rand`,
/// as in `rand.Read(buf)` or `rand.Text()`.
///
/// Reported are calls of functions of `math/rand` or `math/rand/v2`, resolved through the
/// imports, whose value is assigned to a variable or field, or returned from a function,
/// whose name contains `token`, `secret`, `password`, `passwd`, `nonce`, `salt`, `apikey`
/// or `sessionid`, or a name ending in `key` other than one of a few names such as
/// `cacheKey`, in any case.
pub(crate) struct PredictableRandomSecret(RuleInfo);

impl PredictableRandomSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "predictable-random-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-338"],
            "a token, key, password or salt is made from `math/rand`, whose output can be predicted",
        ))
    }
}

impl Default for PredictableRandomSecret {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PredictableRandomSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["math/rand", "math/rand/v2"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"math/rand") && !scope::imports(tree, b"math/rand/v2") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(called(&scopes, call), Some((b"math/rand" | b"math/rand/v2", _))) {
                continue;
            }
            let Some(name) = receiving_name(call) else { continue };
            if !secret_name(&name) {
                continue;
            }
            cx.report(call, format!("`{name}` is made from `math/rand`, whose values can be predicted"))
                .note("use `crypto/rand` for secrets")
                .emit();
        }
    }
}

/// The name of what receives the value of an expression: the variable or field it is
/// assigned to, the key it is given for, or the function that returns it.
fn receiving_name(expr: SyntaxNode<'_>) -> Option<String> {
    let mut node = expr;
    // Conversions and arithmetic around the call, as in `int(rand.Int31())`, pass it on.
    while let Some(parent) = node.parent() {
        let kind = parent.kind();
        if kind == EXPR_LIST {
            let holder = parent.parent()?;
            let index = parent.children().position(|c| c == node)?;
            return match holder.kind() {
                k if k == ASSIGN_STMT || k == SHORT_VAR_DECL => {
                    let targets = holder.first_child().filter(|t| *t != parent)?;
                    let target = targets.children().nth(index)?;
                    last_ident(target)
                }
                k if k == VAR_SPEC => holder
                    .child_tokens()
                    .filter(|t| t.kind() == IDENT)
                    .nth(index)
                    .map(|t| String::from_utf8_lossy(t.text()).into_owned()),
                k if k == RETURN_STMT => holder
                    .ancestors()
                    .find(|f| f.kind() == FUNC_DECL)
                    .and_then(|f| f.child_token(IDENT))
                    .map(|t| String::from_utf8_lossy(t.text()).into_owned()),
                _ => None,
            };
        }
        if kind == KEYED_ELEMENT {
            let key = parent.first_child().filter(|k| *k != node)?;
            return last_ident(key);
        }
        if kind != CALL_EXPR
            && kind != tx0_go::kind::ARG_LIST
            && kind != tx0_go::kind::BINARY_EXPR
            && kind != tx0_go::kind::PAREN_EXPR
        {
            return None;
        }
        node = parent;
    }
    None
}

/// The last identifier of a name or selector, as `token` in `s.token`.
fn last_ident(node: SyntaxNode<'_>) -> Option<String> {
    let token = if node.kind() == NAME || node.kind() == SELECTOR_EXPR {
        node.last_token()?
    } else {
        return None;
    };
    Some(String::from_utf8_lossy(token.text()).into_owned())
}

/// Words in names that mark a secret.
const SECRET_WORDS: [&str; 8] =
    ["apikey", "nonce", "passwd", "password", "salt", "secret", "sessionid", "token"];

/// Names ending in `key` that are not secrets.
const PLAIN_KEYS: [&str; 8] =
    ["cachekey", "hashkey", "idempotencykey", "key", "lookupkey", "mapkey", "partitionkey", "sortkey"];

fn secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase().replace('_', "");
    SECRET_WORDS.iter().any(|w| lower.contains(w))
        || (lower.ends_with("key") && !PLAIN_KEYS.contains(&lower.as_str()))
}
