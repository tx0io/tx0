use tx0_c::kind::{ASSIGN_EXPR, EQ, FIELD_EXPR, INIT_DECLARATOR, NAME_REF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::{declarator_name, unparen};

/// `session->token = rand();`: `rand` and `random` are generators whose whole state can
/// be worked out from a few outputs, and are often seeded with the time. Keys, tokens,
/// salts and nonces need a cryptographic source such as `getrandom` or `arc4random`.
///
/// The result must be stored, directly or in an expression, in a variable or field whose
/// name has a part such as `key`, `token`, `secret`, `nonce`, `salt` or `password`.
pub(crate) struct PredictableRandomSecret(RuleInfo);

impl PredictableRandomSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "predictable-random-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-338"],
            "a value that looks like a secret is made with `rand`, whose output can be predicted",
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
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
            .tokens(&["rand", "random", "lrand48", "drand48", "mrand48"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"rand", b"random", b"lrand48", b"drand48", b"mrand48"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(target) = destination(call.node) else { continue };
            if !secret_name(&target) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.node, format!("`{target}` is made with `{name}`, whose output can be predicted"))
                .note("use a cryptographic source such as `getrandom` or `arc4random` for secrets")
                .emit();
        }
    }
}

/// The name of what a value is stored in: the variable it initializes, or the variable or
/// field it is assigned to.
fn destination(call: SyntaxNode<'_>) -> Option<String> {
    let holder = call.ancestors().find(|a| a.kind() == ASSIGN_EXPR || a.kind() == INIT_DECLARATOR)?;
    holder.child_token(EQ)?;
    let name = if holder.kind() == INIT_DECLARATOR {
        declarator_name(holder.first_child()?)?
    } else {
        let target = unparen(holder.first_child()?);
        if target.first_child().is_some_and(|c| c.descendants().any(|d| d == call)) {
            return None;
        }
        match target.kind() {
            k if k == NAME_REF => target.first_token()?,
            k if k == FIELD_EXPR => target.last_token()?,
            _ => return None,
        }
    };
    Some(String::from_utf8_lossy(name.text()).into_owned())
}

/// Whether a name has a part, between underscores or at a change to capitals, that names a
/// secret.
fn secret_name(name: &str) -> bool {
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    for c in name.chars() {
        if c == '_'
            || (c.is_ascii_uppercase()
                && !current.is_empty()
                && !current.ends_with(|p: char| p.is_ascii_uppercase()))
        {
            if !current.is_empty() {
                parts.push(std::mem::take(&mut current).to_ascii_lowercase());
            }
            if c == '_' {
                continue;
            }
        }
        current.push(c);
    }
    if !current.is_empty() {
        parts.push(current.to_ascii_lowercase());
    }
    let secrets =
        ["key", "token", "secret", "nonce", "salt", "password", "passwd", "iv", "otp", "cookie", "csrf"];
    parts.iter().any(|p| secrets.contains(&p.as_str()) || p.ends_with("key") && p.len() > 3 && p != "hotkey")
}
