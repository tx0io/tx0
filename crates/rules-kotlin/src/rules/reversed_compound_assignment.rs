use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `total =+ price` assigns `+price` to `total`, and `count =- 1` assigns `-1`: the
/// operator was meant to be `+=` or `-=`, with its two characters swapped. The code
/// compiles and quietly replaces the value instead of updating it.
///
/// Reported when `=` is followed by `+` or `-` with no space between them but a space
/// after, the way a swapped compound operator is written. `x = -1` and `x=-1` are left
/// alone.
pub(crate) struct ReversedCompoundAssignment(RuleInfo);

impl ReversedCompoundAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "reversed-compound-assignment",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`=+` or `=-` assigns a signed value where `+=` or `-=` was meant",
        ))
    }
}

impl Default for ReversedCompoundAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReversedCompoundAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("=+") && !cx.text_has("=-") {
            return;
        }
        for node in cx.nodes_of(ASSIGNMENT) {
            let Some(eq) = operator(node).filter(|t| t.kind() == EQ) else { continue };
            let Some((_, value)) = operands(node) else { continue };
            if value.kind() != PREFIX_EXPR {
                continue;
            }
            let Some(sign) = value.first_token().filter(|t| matches!(t.kind(), PLUS | MINUS)) else {
                continue;
            };
            let Some(operand) = value.first_child() else { continue };
            let spaced_before = eq.prev_token().is_some_and(|t| t.text_range().end < eq.text_range().start);
            let joined = sign.text_range().start == eq.text_range().end;
            let spaced_after = operand.text_range().start > sign.text_range().end;
            if !(spaced_before && joined && spaced_after) {
                continue;
            }
            let written = token_text(sign);
            cx.report(
                node,
                format!(
                    "`={written}` assigns `{written}{}`; `{written}=` was probably meant",
                    cx.one_line(operand)
                ),
            )
            .note(format!("write `{written}=` to update the value, or `= {written}x` to assign a signed one"))
            .emit();
        }
    }
}
