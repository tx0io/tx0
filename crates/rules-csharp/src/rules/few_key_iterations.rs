use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG, ARG_LIST, INT_LITERAL, LITERAL, OBJECT_CREATION};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{calls_named, unparen};
use crate::types::{type_child, type_text};

/// PBKDF2 slows down guessing by repeating its hash; with a few thousand rounds, a leaked
/// hash can be brute-forced on ordinary hardware. Current guidance asks for hundreds of
/// thousands of rounds of SHA-256. Reported are literal iteration counts below 10,000 passed
/// to `new Rfc2898DeriveBytes` and `Rfc2898DeriveBytes.Pbkdf2`, and constructors of
/// `Rfc2898DeriveBytes` without a count, which use 1,000.
pub(crate) struct FewKeyIterations(RuleInfo);

impl FewKeyIterations {
    pub(crate) fn new() -> Self {
        Self(info(
            "few-key-iterations",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-916"],
            "a key is derived from a password with fewer than 10,000 iterations",
        ))
    }
}

impl Default for FewKeyIterations {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FewKeyIterations {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for creation in cx.nodes_of(OBJECT_CREATION) {
            if created(creation).as_deref() != Some("Rfc2898DeriveBytes") {
                continue;
            }
            let args: Vec<SyntaxNode<'_>> = creation
                .child(ARG_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|c| c.kind() == ARG)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
                .collect();
            match args.get(2).and_then(|a| int_value(*a).map(|v| (*a, v))) {
                Some((arg, value)) if value < 10_000 => {
                    cx.report(arg, format!("{value} iterations are too few to slow down guessing")).emit();
                }
                None if args.len() == 2 => {
                    cx.report(
                        creation,
                        "without a count, 1000 iterations are used, too few to slow down guessing",
                    )
                    .emit();
                }
                _ => {}
            }
        }
        for call in calls_named(cx, &["Pbkdf2"]) {
            let args: Vec<SyntaxNode<'_>> = call.arguments().collect();
            if let Some((arg, value)) =
                args.get(2).and_then(|a| int_value(*a).map(|v| (*a, v))).filter(|(_, v)| *v < 10_000)
            {
                cx.report(arg, format!("{value} iterations are too few to slow down guessing")).emit();
            }
        }
    }
}

/// The simple name of the type an object creation creates: `MD5CryptoServiceProvider` for
/// `new System.Security.Cryptography.MD5CryptoServiceProvider()`.
fn created(creation: SyntaxNode<'_>) -> Option<String> {
    let name = type_text(type_child(creation)?);
    let simple = name.rsplit('.').next().unwrap_or(&name);
    Some(simple.split('<').next().unwrap_or(simple).to_owned())
}

/// The value of an integer literal, underscores allowed.
fn int_value(expr: SyntaxNode<'_>) -> Option<i64> {
    let expr = unparen(expr);
    let token = expr.first_token()?;
    if expr.kind() != LITERAL || token.kind() != INT_LITERAL {
        return None;
    }
    String::from_utf8_lossy(token.text()).replace('_', "").parse().ok()
}
