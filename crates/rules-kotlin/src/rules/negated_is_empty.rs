use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `!items.isEmpty()` makes the reader undo a negation; `items.isNotEmpty()` says it
/// directly, and likewise `isNotBlank()` for `!text.isBlank()`.
pub(crate) struct NegatedIsEmpty(RuleInfo);

impl NegatedIsEmpty {
    pub(crate) fn new() -> Self {
        Self(info(
            "negated-emptiness-check",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`!x.isEmpty()` negates a check that has a positive form, `isNotEmpty()`",
        ))
    }
}

impl Default for NegatedIsEmpty {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegatedIsEmpty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(PREFIX_EXPR) {
            if node.first_token().is_none_or(|t| t.kind() != BANG) {
                continue;
            }
            let Some(call) = node.first_child().and_then(Call::of) else { continue };
            let positive = match call.name() {
                Some("isEmpty") => "isNotEmpty",
                Some("isBlank") => "isNotBlank",
                _ => continue,
            };
            if call.arg_count() != 0 || call.callee.kind() != DOT_EXPR {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            let replacement = format!("{}.{positive}()", text(receiver));
            cx.report(node, format!("`{positive}()` says this without the negation"))
                .fix(
                    Applicability::Safe,
                    format!("use `{positive}()`"),
                    vec![tx0_rule::replace(node, replacement)],
                )
                .emit();
        }
    }
}
