use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CALL_EXPR, NAME_REF};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::{Constant, constant, unparen};

/// `bcrypt.hash(password, 4)`, `crypto.pbkdf2Sync(password, salt, 1000, 32, "sha256")`: the
/// work factor of a password hash is what makes guessing slow once the hashes leak. bcrypt
/// with fewer than 10 rounds, or PBKDF2 with fewer than 10,000 iterations, lets a single
/// graphics card try billions of passwords a day (CWE-916).
///
/// Reported are the rounds of `hash`, `hashSync`, `genSalt` and `genSaltSync` from `bcrypt`
/// or `bcryptjs` below 10, and the iterations of `pbkdf2` and `pbkdf2Sync` from `crypto`
/// below 10,000, when they are a number literal or a `const` initialized with one. Test
/// files, which lower the cost to run fast, are left alone.
pub(crate) struct WeakPasswordHashCost(RuleInfo);

impl WeakPasswordHashCost {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-password-hash-cost",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-916"],
            "passwords are hashed with a work factor low enough to make guessing cheap",
        ))
    }
}

impl Default for WeakPasswordHashCost {
    fn default() -> Self {
        Self::new()
    }
}

/// The number an argument is, directly or through a `const`.
fn number(scopes: &Scopes<'_>, arg: SyntaxNode<'_>) -> Option<f64> {
    let arg = unparen(arg);
    let arg = if arg.kind() == NAME_REF { calls::single_value(scopes, arg)? } else { arg };
    match constant(arg)? {
        Constant::Number(n) => Some(n),
        _ => None,
    }
}

impl Rule for WeakPasswordHashCost {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["bcrypt", "pbkdf2"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || tx0_rule::in_test_directory(cx.path()) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in calls::named(cx, &["hash", "hashSync", "genSalt", "genSaltSync", "pbkdf2", "pbkdf2Sync"])
        {
            let Some(qualified) = calls::callee(call).and_then(|c| calls::qualified(&scopes, c)) else {
                continue;
            };
            let Some((module, function)) = qualified.split_once('.') else { continue };
            let (position, minimum, unit) = match (module, function) {
                ("bcrypt" | "bcryptjs", "hash" | "hashSync") => (1, 10.0, "rounds"),
                ("bcrypt" | "bcryptjs", "genSalt" | "genSaltSync") => (0, 10.0, "rounds"),
                ("crypto", "pbkdf2" | "pbkdf2Sync") => (2, 10_000.0, "iterations"),
                _ => continue,
            };
            let Some(arg) = calls::args(call).get(position).copied() else { continue };
            if let Some(n) = number(&scopes, arg)
                && n < minimum
            {
                found.push((arg, n, minimum, unit));
            }
        }
        for (arg, n, minimum, unit) in found {
            cx.report(arg, format!("{n} {unit} make this password hash cheap to guess; use at least {minimum}"))
                .note("raise the work factor as far as login time allows: 12 or more bcrypt rounds, hundreds of thousands of PBKDF2 iterations")
                .emit();
        }
    }
}
