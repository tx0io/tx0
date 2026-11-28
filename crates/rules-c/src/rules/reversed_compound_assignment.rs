use tx0_c::kind::{ASSIGN_EXPR, EQ, MINUS, PLUS, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;

/// `total =+ n;`: this assigns `+n` to `total` instead of adding to it, and `x =- 1`
/// assigns minus one. Written with the sign right after `=` and a space after the sign, it
/// reads like the compound assignment with its two characters swapped.
pub(crate) struct ReversedCompoundAssignment(RuleInfo);

impl ReversedCompoundAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "reversed-compound-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assignment is written `=+` or `=-` where `+=` or `-=` was probably meant",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(eq) = assign.child_token(EQ) else { continue };
            let Some(value) = assign.children().nth(1).filter(|v| v.kind() == PREFIX_EXPR) else { continue };
            let Some(sign) = value.first_token().filter(|t| t.kind() == PLUS || t.kind() == MINUS) else {
                continue;
            };
            let Some(operand) = value.first_child() else { continue };
            let text = cx.text().as_bytes();
            let joined = eq.text_range().end == sign.text_range().start;
            let spaced_before =
                eq.text_range().start > 0 && text[eq.text_range().start as usize - 1].is_ascii_whitespace();
            let spaced_after = sign.text_range().end < operand.text_range().start;
            if !joined || !spaced_before || !spaced_after || !as_written(&scopes, assign) {
                continue;
            }
            let swapped = if sign.kind() == PLUS { "+=" } else { "-=" };
            let written = if sign.kind() == PLUS { "=+" } else { "=-" };
            cx.report(value, format!("`{written}` assigns a signed value; `{swapped}` was probably meant"))
                .emit();
        }
    }
}
