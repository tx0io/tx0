use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::LITERAL;
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, calls_named};
use crate::syntax::unparen;

/// `math.isclose(x, 0)`: without `abs_tol`, `isclose` only allows a difference relative
/// to the size of the values, and relative to zero that is zero, so the test is true only
/// for exactly `0.0`. A small `abs_tol` says how close to zero counts.
pub(crate) struct IscloseWithoutAbsTol(RuleInfo);

impl IscloseWithoutAbsTol {
    pub(crate) fn new() -> Self {
        Self(info(
            "isclose-without-abs-tol",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`math.isclose` compares with zero without `abs_tol`, so only exact zero passes",
        ))
    }
}

impl Default for IscloseWithoutAbsTol {
    fn default() -> Self {
        Self::new()
    }
}

fn is_zero(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    node.kind() == LITERAL && matches!(node.text(), b"0" | b"0.0" | b"0." | b".0")
}

impl Rule for IscloseWithoutAbsTol {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["math.isclose", "cmath.isclose"]) {
            let Some(args) = Args::of(call) else { continue };
            if args.unpacked || args.keyword("abs_tol").is_some() {
                continue;
            }
            let zero = [args.get(0, "a"), args.get(1, "b")].into_iter().flatten().any(is_zero);
            if zero {
                cx.report(call, "relative to zero no difference is allowed, so only exact zero is close")
                    .note("pass `abs_tol=` to say how close to zero counts")
                    .emit();
            }
        }
    }
}
