use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, FUNC_LIT, IMPORT_DECL, NAME, RETURN_STMT, STRING};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::jwt_unverified::jwt;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, constant_bytes, method_call, unparen};

/// `token.SignedString([]byte("secret"))`, or a key function that returns
/// `[]byte("secret")`: the key that signs and checks the tokens is in the source, so
/// everyone who can read it can issue tokens with any claims (CWE-798, CWE-321). The key
/// belongs in the environment or a secret store.
///
/// In files that import `github.com/golang-jwt/jwt` (any major version) or
/// `github.com/dgrijalva/jwt-go`, reported is a key fixed by the program, given to
/// `SignedString` or returned by a function literal passed to `Parse` or
/// `ParseWithClaims`: a conversion of a constant string, a byte literal, zeros from
/// `make`, or a package-level variable declared with a conversion of a constant string.
pub(crate) struct HardcodedJwtKey(RuleInfo);

impl HardcodedJwtKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-jwt-key",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-798"],
            "a JSON Web Token is signed or checked with a key written in the source",
        ))
    }
}

impl Default for HardcodedJwtKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedJwtKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["jwt"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let imported = cx
            .tree()
            .root()
            .children()
            .filter(|n| n.kind() == IMPORT_DECL)
            .flat_map(SyntaxNode::descendants)
            .filter_map(|s| s.child_token(STRING))
            .any(|s| {
                let t = s.text().trim_ascii();
                jwt(t.strip_prefix(b"\"").and_then(|t| t.strip_suffix(b"\"")).unwrap_or(t))
            });
        if !imported {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, method)) = method_call(call) else { continue };
            match method {
                b"SignedString" => {
                    if let [key] = arguments(call).as_slice()
                        && fixed_key(&scopes, *key)
                    {
                        found.push(*key);
                    }
                }
                b"Parse" | b"ParseWithClaims" => {
                    for lit in arguments(call).into_iter().filter(|a| a.kind() == FUNC_LIT) {
                        let returned = lit
                            .descendants()
                            .filter(|r| r.kind() == RETURN_STMT)
                            .filter_map(|r| r.first_child().and_then(SyntaxNode::first_child))
                            .find(|v| fixed_key(&scopes, *v));
                        found.extend(returned);
                    }
                }
                _ => {}
            }
        }
        for key in found {
            cx.report(key, "this token key is fixed in the source, so anyone who reads it can issue tokens")
                .note("read the key from the environment or a secret store")
                .emit();
        }
    }
}

/// Whether a key expression is fixed by the program.
fn fixed_key(scopes: &Scopes<'_>, key: SyntaxNode<'_>) -> bool {
    let key = unparen(key);
    if constant_bytes(scopes, key) {
        return true;
    }
    if key.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { kind: DeclKind::Var, value: Some(value), package_level: true, .. }) =
        scopes.resolve(key)
    else {
        return false;
    };
    let value = unparen(value);
    value.kind() == CALL_EXPR && constant_bytes(scopes, value)
}
