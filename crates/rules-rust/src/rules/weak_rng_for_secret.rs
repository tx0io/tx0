use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::syntax::*;

declare! {
    /// Fast generators such as `fastrand`, `SmallRng`, PCG and xorshift are built for speed
    /// and statistics, not to be unpredictable: a few outputs reveal their state, and the
    /// rest of the sequence with it (CWE-338). A session token, password, nonce or salt made
    /// with one can be guessed. `rand::rngs::OsRng`, `rand::rng()` (`thread_rng` in older
    /// versions) or `getrandom` give values fit for secrets.
    ///
    /// Reported where such a generator is called inside a `let`, assignment, struct field or
    /// function whose name says it holds a token, secret, password, nonce, salt, key or
    /// one-time code. Tests are left out.
    WeakRngForSecret, "predictable-secret", Recommended, Warning, ["security", "cwe-338"],
    "a secret such as a token or password is made with a generator that is not cryptographically secure"
}

/// Types of generators that are not cryptographically secure.
const WEAK_TYPES: [&str; 12] = [
    "SmallRng",
    "Pcg32",
    "Pcg64",
    "Pcg64Mcg",
    "Lcg64Xsh32",
    "XorShiftRng",
    "Xoshiro256PlusPlus",
    "Xoshiro256StarStar",
    "Xoroshiro128PlusPlus",
    "WyRand",
    "Rand32",
    "Rand64",
];

impl WeakRngForSecret {
    fn run(cx: &mut Context<'_>) {
        let candidates =
            ["fastrand", "oorandom", "SmallRng", "Pcg", "XorShift", "Xoshiro", "Xoroshiro", "WyRand"];
        if !candidates.iter().any(|c| cx.text_has(c)) {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let Some(path) = c.path() else { continue };
            let weak = path.starts_with("fastrand::")
                || path.starts_with("oorandom::")
                || path.split("::").any(|s| WEAK_TYPES.contains(&s));
            if !weak || in_test(cx, call) {
                continue;
            }
            let Some(name) = holder_name(call) else { continue };
            let generator = path.split("::").next().unwrap_or(&path).to_string();
            cx.report(call, format!("`{name}` is made with `{generator}`, whose output can be predicted"))
                .note("use a cryptographically secure generator, as `rand::rngs::OsRng` or `getrandom`")
                .emit();
        }
    }
}

/// The secret-like name of what the call's value goes into: the nearest `let`, assignment,
/// struct field or function around it.
fn holder_name(call: SyntaxNode<'_>) -> Option<String> {
    for ancestor in call.ancestors() {
        let name = match ancestor.kind() {
            LET_STMT => {
                ancestor.first_child().filter(|p| p.kind() == IDENT_PAT).and_then(item_name).map(String::from)
            }
            ASSIGN_EXPR => operation(ancestor).map(|o| last_segment(o.left)),
            RECORD_EXPR_FIELD => ancestor.first_token().map(|t| text(t).to_string()),
            FN => item_name(ancestor).map(String::from),
            _ => continue,
        };
        return name.filter(|n| secret_like(n));
    }
    None
}

fn last_segment(expr: SyntaxNode<'_>) -> String {
    expr.last_token().map(|t| text(t).to_string()).unwrap_or_default()
}

/// Whether a name says it holds a secret.
fn secret_like(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('_').collect();
    let words = [
        "token",
        "tokens",
        "secret",
        "password",
        "passwd",
        "nonce",
        "salt",
        "otp",
        "csrf",
        "apikey",
        "verifier",
        "passphrase",
    ];
    parts.iter().any(|p| words.contains(p))
        || lower.contains("api_key")
        || lower.contains("session_id")
        || lower.contains("private_key")
        || lower.contains("secret_key")
        || lower.contains("signing_key")
        || lower.contains("encryption_key")
}
