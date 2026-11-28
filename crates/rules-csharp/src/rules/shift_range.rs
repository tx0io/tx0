use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, INT_LITERAL, LITERAL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{operation, unparen};
use crate::types::{is_integral, type_of};

/// C# masks shift counts: an `int` shifted by 32 is shifted by 0, a `long` by 64 likewise. So
/// `1 << 32` is 1, not 4294967296. A count of 64 or more is wrong for every type; 32 to 63 is
/// wrong when the shifted value is an `int` or `uint` literal or variable.
pub(crate) struct ShiftRange(RuleInfo);

impl ShiftRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "shift-range",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a shift count is at least the number of bits of the shifted value",
        ))
    }
}

impl Default for ShiftRange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShiftRange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.operator, "<<" | ">>" | ">>>") {
                continue;
            }
            let right = unparen(op.right);
            let Some(token) = right.first_token() else { continue };
            if right.kind() != LITERAL || token.kind() != INT_LITERAL {
                continue;
            }
            let Ok(count) = String::from_utf8_lossy(token.text()).replace('_', "").parse::<u64>() else {
                continue;
            };
            let width = match type_of(op.left).as_deref() {
                Some("int" | "uint") => 32,
                Some("long" | "ulong") => 64,
                _ if count >= 64 && type_of(op.left).is_some_and(|t| is_integral(&t)) => 64,
                _ => continue,
            };
            if count >= width {
                cx.report(expr, format!("shifting by {count} shifts by {} because the count is masked to the width of the value", count % width)).emit();
            }
        }
    }
}
