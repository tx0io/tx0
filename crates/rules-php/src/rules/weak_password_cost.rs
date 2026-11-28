use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{calls, int_value, string_value, unparen};

rule! {
    /// `password_hash($p, PASSWORD_BCRYPT, ['cost' => 4])` or `hash_pbkdf2('sha256', $p,
    /// $salt, 1000)`: a low work factor makes every guess cheap, so stolen hashes fall to
    /// a brute-force search quickly. Keep bcrypt's cost at 10 or more and PBKDF2 at
    /// 100,000 iterations or more, or use the defaults of `password_hash`.
    WeakPasswordCost,
    "weak-password-cost",
    Default,
    Error,
    ["security", "cwe-916"],
    "a password hash is made with a low work factor",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("password_hash") && !cx.text().contains("hash_pbkdf2") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx) {
        match call.name() {
            "password_hash" | "password_needs_rehash" => {
                let Some(options) = call.arg(2).map(unparen).filter(|o| o.kind() == ARRAY_EXPR) else {
                    continue;
                };
                for element in options.children() {
                    let mut parts = element.children();
                    let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
                    if string_value(key).as_deref() == Some("cost")
                        && let Some(cost) = int_value(value).filter(|c| *c < 10)
                    {
                        found.push((value, format!("a bcrypt cost of {cost} is too low")));
                    }
                }
            }
            "hash_pbkdf2" => {
                if let Some((node, n)) =
                    call.arg(3).and_then(|a| Some((a, int_value(a)?))).filter(|(_, n)| *n < 10_000)
                {
                    found.push((node, format!("{n} iterations are too few")));
                }
            }
            _ => {}
        }
    }
    for (node, message) in found {
        cx.report(node, message).note("raise the work factor, or use the defaults of `password_hash`").emit();
    }
}
