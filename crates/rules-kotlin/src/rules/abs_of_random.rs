use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `abs(key.hashCode()) % buckets` assumes a non-negative result, but `abs(Int.MIN_VALUE)` is
/// `Int.MIN_VALUE`, which stays negative, so one hash in four billion gives a negative index.
/// `Math.floorMod`, `mod`, or masking with `and Int.MAX_VALUE` gives a non-negative value.
///
/// Reported for `abs`, `Math.abs` and `absoluteValue` applied to `hashCode()`, and to
/// `nextInt()` or `nextLong()` without bounds.
pub(crate) struct AbsOfRandom(RuleInfo);

impl AbsOfRandom {
    pub(crate) fn new() -> Self {
        Self(info(
            "abs-can-be-negative",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the absolute value of a hash code or random integer is taken, which is negative for the minimum value",
        ))
    }
}

impl Default for AbsOfRandom {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AbsOfRandom {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("abs")
                || call.receiver().is_some_and(|r| !names(r, "Math") && !names(r, "StrictMath"))
            {
                continue;
            }
            let args = call.args();
            let [arg] = args.as_slice() else { continue };
            if let Some(source) = unbounded(*arg) {
                cx.report(
                    node,
                    format!("`abs({source})` is negative when `{source}` gives the minimum value"),
                )
                .note("use `mod`, `Math.floorMod` or `and Int.MAX_VALUE` for a value that is never negative")
                .emit();
            }
        }
        for node in cx.nodes_of(DOT_EXPR) {
            if node.last_token().is_none_or(|t| t.text() != b"absoluteValue") {
                continue;
            }
            let Some(receiver) = node.first_child() else { continue };
            if let Some(source) = unbounded(receiver) {
                cx.report(
                    node,
                    format!("`{source}.absoluteValue` is negative when `{source}` gives the minimum value"),
                )
                .note("use `mod`, `Math.floorMod` or `and Int.MAX_VALUE` for a value that is never negative")
                .emit();
            }
        }
    }
}

/// For a call of `hashCode()`, or of `nextInt()` or `nextLong()` without bounds, its text.
fn unbounded(expr: SyntaxNode<'_>) -> Option<String> {
    let call = Call::of(unparen(expr))?;
    let name = call.name()?;
    let fits = name == "hashCode" || matches!(name, "nextInt" | "nextLong") && call.receiver().is_some();
    (fits && call.arg_count() == 0 && call.lambdas().is_empty()).then(|| one_line(unparen(expr)))
}
