use crate::syntax::{calls_named, is_string_literal, operation, unparen};
use crate::types::type_of;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `sb.Append(a + ": " + b)` concatenates into a new string and then copies it into the
/// builder; chained `Append` calls, or an interpolated string, which `Append` writes
/// directly, avoid the temporary string.
pub(crate) struct AppendOfConcatenation(RuleInfo);

impl AppendOfConcatenation {
    pub(crate) fn new() -> Self {
        Self(info(
            "append-of-concatenation",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`StringBuilder.Append` is given a string built with `+`, which allocates the joined string first",
        ))
    }
}

impl Default for AppendOfConcatenation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AppendOfConcatenation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Append", "AppendLine"]) {
            let Some(receiver) = call.receiver else { continue };
            if !type_of(receiver).is_some_and(|t| t.ends_with("StringBuilder")) || call.arg_count() != 1 {
                continue;
            }
            let Some(arg) = call.arguments().next().map(unparen) else { continue };
            let Some(op) = operation(arg) else { continue };
            let literal_side = is_string_literal(unparen(op.left))
                || is_string_literal(unparen(op.right))
                || operation(unparen(op.left)).is_some_and(|o| o.operator == "+");
            if op.operator == "+"
                && literal_side
                && !(is_string_literal(unparen(op.left)) && is_string_literal(unparen(op.right)))
            {
                cx.report(arg, "the argument of `Append` is concatenated first")
                    .note("chain `Append` calls")
                    .emit();
            }
        }
    }
}
