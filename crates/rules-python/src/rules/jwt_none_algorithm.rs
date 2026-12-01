use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, LIST_EXPR, SET_EXPR, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, calls_named};
use crate::syntax::{string_value, unparen};

/// `jwt.decode(token, key, algorithms=["HS256", "none"])` accepts tokens signed with the
/// algorithm `none`, which have no signature at all: anyone can write a token with any
/// claims, set its header to `"alg": "none"` and pass the check (CWE-347). Likewise
/// `jwt.encode(claims, None, algorithm="none")` issues tokens that anyone can forge.
///
/// Reported is a call of `jwt.decode` (`PyJWT`) or `jose.jwt.decode` whose `algorithms` is a
/// list, tuple or set literal holding the string `"none"` in any case, and a call of
/// `jwt.encode` or `jose.jwt.encode` whose `algorithm` is that string.
pub(crate) struct JwtNoneAlgorithm(RuleInfo);

impl JwtNoneAlgorithm {
    pub(crate) fn new() -> Self {
        Self(info(
            "jwt-none-algorithm",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-347"],
            "a JSON Web Token is accepted or issued with the algorithm `none`, which has no signature",
        ))
    }
}

impl Default for JwtNoneAlgorithm {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JwtNoneAlgorithm {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["one\"", "one'", "ONE\"", "ONE'"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let names = ["jwt.decode", "jose.jwt.decode", "jwt.encode", "jose.jwt.encode"];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            if name.ends_with("decode") {
                let Some(algorithms) = args.keyword("algorithms").map(unparen) else { continue };
                if ![LIST_EXPR, TUPLE_EXPR, SET_EXPR].contains(&algorithms.kind()) {
                    continue;
                }
                if let Some(none) = algorithms.children().find(|a| is_none_name(*a)) {
                    cx.report(none, "tokens without a signature pass this check, since `none` is accepted")
                        .note("list only the algorithms the tokens are signed with")
                        .emit();
                }
            } else if let Some(algorithm) = args.keyword("algorithm").filter(|a| is_none_name(*a)) {
                cx.report(algorithm, "this token is issued without a signature, so anyone can forge one")
                    .note("sign tokens with an algorithm such as `HS256` or `RS256`")
                    .emit();
            }
        }
    }
}

/// Whether an expression is the string literal `"none"`, in any case.
fn is_none_name(expr: SyntaxNode<'_>) -> bool {
    string_value(unparen(expr)).is_some_and(|v| v.value.eq_ignore_ascii_case(b"none"))
}
