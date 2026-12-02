use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{LITERAL, METHOD_CALL, NAME_REF, STRING_LITERAL, TEXT_BLOCK};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{Call, calls_named, unparen};

/// A JSON Web Token signed with a secret written in the code can be forged by anyone who
/// can read the code or the built artifact: the secret is all it takes to sign a token
/// with any claims (CWE-798, CWE-321).
///
/// Reported is a string literal, or a variable or constant of this file initialized with
/// one, as the secret of `Algorithm.HMAC256`, `HMAC384` or `HMAC512` of the auth0 library,
/// as the bytes given to jjwt's `Keys.hmacShaKeyFor` (through `getBytes()` or
/// `Decoders.BASE64.decode`), or as the key of jjwt's `signWith(algorithm, key)` and
/// `setSigningKey(key)`. Test code is left alone.
pub(crate) struct JwtSecretInCode(RuleInfo);

impl JwtSecretInCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "jwt-secret-in-code",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-798"],
            "a JSON Web Token is signed or checked with a secret written in the code",
        ))
    }
}

impl Default for JwtSecretInCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JwtSecretInCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || !(cx.text_has("Algorithm") || cx.text_has("Keys") || cx.text_has("Jwts")) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (_, call) in calls_named(cx, &["HMAC256", "HMAC384", "HMAC512"]) {
            if call.receiver.is_some_and(|r| unparen(r).text() == b"Algorithm")
                && let Some(arg) = call.arguments().next()
                && literal_bytes(&scopes, arg)
            {
                found.push(arg);
            }
        }
        for (_, call) in calls_named(cx, &["hmacShaKeyFor"]) {
            if call.receiver.is_some_and(|r| unparen(r).text() == b"Keys")
                && let Some(arg) = call.arguments().next()
                && literal_bytes(&scopes, arg)
            {
                found.push(arg);
            }
        }
        if cx.text_has("Jwts") {
            for (_, call) in calls_named(cx, &["signWith", "setSigningKey"]) {
                let key =
                    if call.named("signWith") { call.arguments().nth(1) } else { call.arguments().next() };
                if let Some(key) = key
                    && literal_bytes(&scopes, key)
                {
                    found.push(key);
                }
            }
        }
        found.sort_by_key(|n| n.id());
        found.dedup();
        for node in found {
            cx.report(node, "this token secret is written in the code")
                .note("read the secret from the environment or a secret store at run time")
                .emit();
        }
    }
}

/// Whether an expression is a string literal, a literal's `getBytes(...)`, its
/// `Decoders.BASE64.decode(...)`, or a variable of this file initialized with one of these.
fn literal_bytes(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    literal_at(scopes, expr, 3)
}

fn literal_at(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, depth: u32) -> bool {
    let expr = unparen(expr);
    if expr.kind() == LITERAL {
        return expr
            .first_token()
            .is_some_and(|t| (t.kind() == STRING_LITERAL || t.kind() == TEXT_BLOCK) && t.text().len() > 2);
    }
    if depth == 0 {
        return false;
    }
    if let Some(call) = Call::of(expr) {
        let wraps = call.named("getBytes") && call.receiver.is_some_and(|r| literal_at(scopes, r, depth - 1));
        let decodes = call.named("decode")
            && call.arguments().next().is_some_and(|a| literal_at(scopes, a, depth - 1))
            && call.receiver.is_some_and(|r| {
                let text = r.text();
                text.ends_with(b"BASE64") || text.ends_with(b"BASE64URL") || text.ends_with(b"getDecoder()")
            });
        return wraps || decodes;
    }
    if expr.kind() == NAME_REF
        && let Target::Variable(var) = scopes.resolve(expr)
        && var.node.kind() == tx0_java::kind::DECLARATOR
    {
        // A variable assigned again holds something else by the time it is used.
        let reassigned = scopes.references(var).any(|t| {
            let name = t.parent();
            name.parent().and_then(super::facts::changed_by) == Some(name)
        });
        return !reassigned
            && var
                .node
                .children()
                .last()
                .is_some_and(|init| init != expr && literal_at(scopes, init, depth - 1));
    }
    false
}
