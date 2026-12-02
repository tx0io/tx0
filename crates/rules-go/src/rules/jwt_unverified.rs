use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{method_call, unparen};

/// `parser.ParseUnverified(token, claims)` or `jwt.SigningMethodNone`: a token whose
/// signature is not checked, or that may be signed with the algorithm `none`, says
/// whatever its sender wants, so claims such as the user or the expiry cannot be trusted.
/// `Parse` with a key function that checks the algorithm verifies the signature.
///
/// In files that import `github.com/golang-jwt/jwt` (any major version) or
/// `github.com/dgrijalva/jwt-go`, reported are calls of a method `ParseUnverified` and
/// uses of the package members `SigningMethodNone` and `UnsafeAllowNoneSignatureType`.
/// A package imported with a version suffix and no name is taken to be named `jwt`.
pub(crate) struct JwtUnverified(RuleInfo);

impl JwtUnverified {
    pub(crate) fn new() -> Self {
        Self(info(
            "jwt-unverified",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-347"],
            "a JSON Web Token is read without checking its signature, or may be unsigned",
        ))
    }
}

impl Default for JwtUnverified {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether an import path is one of the JWT packages.
pub(super) fn jwt(path: &[u8]) -> bool {
    path == b"github.com/dgrijalva/jwt-go"
        || path == b"github.com/golang-jwt/jwt"
        || path.strip_prefix(b"github.com/golang-jwt/jwt/v").is_some_and(|v| v.iter().all(u8::is_ascii_digit))
}

impl Rule for JwtUnverified {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR, SELECTOR_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let imported = tree
            .root()
            .children()
            .filter(|n| n.kind() == tx0_go::kind::IMPORT_DECL)
            .flat_map(tx0_syntax::SyntaxNode::descendants)
            .filter_map(|s| s.child_token(tx0_go::kind::STRING))
            .any(|s| {
                jwt(s
                    .text()
                    .trim_ascii()
                    .strip_prefix(b"\"")
                    .and_then(|t| t.strip_suffix(b"\""))
                    .unwrap_or_default())
            });
        if !imported {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            if matches!(method_call(call), Some((_, b"ParseUnverified"))) {
                found.push((call, "the token is parsed without checking its signature"));
            }
        }
        for selector in cx.nodes_of(SELECTOR_EXPR) {
            let Some(operand) = selector.first_child().filter(|o| o.kind() == NAME) else { continue };
            let Some(member) = selector.child_token(tx0_go::kind::IDENT).map(tx0_syntax::SyntaxToken::text)
            else {
                continue;
            };
            // The name of an import with a major version suffix is not known from its path;
            // such packages are imported as `jwt` by convention.
            let from_jwt = match scopes.imported(unparen(selector)) {
                Some((path, _)) => jwt(path),
                None => operand.text() == b"jwt" && scopes.resolve(operand) == crate::scope::Target::Unknown,
            };
            if !from_jwt {
                continue;
            }
            match member {
                b"SigningMethodNone" => found.push((selector, "the algorithm `none` signs nothing")),
                b"UnsafeAllowNoneSignatureType" => {
                    found.push((selector, "tokens without a signature are accepted"));
                }
                _ => {}
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, message) in found {
            cx.report(node, message).note("verify the signature with a key and a fixed algorithm").emit();
        }
    }
}
