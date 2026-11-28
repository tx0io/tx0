use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{BLOCK, BREAK_STMT, NAME_TOKENS, SWITCH_RULE, YIELD_STMT};
use tx0_rule::replace;

/// A `case` written with `->` never falls through. `case A -> { yield 1; }` says what
/// `case A -> 1;` says, and a `break` at the end of an arrow block does nothing.
///
/// Reported is the block of a `case ->` that holds a single `yield`, and a `break` without
/// a label as the last statement of such a block. The fix for the first writes the value
/// after the arrow.
pub(crate) struct ArrowCaseBlock(RuleInfo);

impl ArrowCaseBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "arrow-case-block",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `case ->` block holds only a `yield`, or ends in a `break` that the arrow already implies",
        ))
    }
}

impl Default for ArrowCaseBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrowCaseBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for rule in cx.nodes_of(SWITCH_RULE) {
            let Some(block) = rule.children().last().filter(|b| b.kind() == BLOCK) else { continue };
            let statements: Vec<_> = block.children().collect();
            if let [only] = statements.as_slice()
                && only.kind() == YIELD_STMT
                && let Some(value) = only.first_child()
            {
                found.push((block, Some((*only, value))));
            } else if let Some(last) = statements.last()
                && last.kind() == BREAK_STMT
                && !last.child_tokens().any(|t| NAME_TOKENS.contains(t.kind()))
            {
                found.push((*last, None));
            }
        }
        for (node, value) in found {
            match value {
                Some((stmt, value)) => {
                    let text = format!("{};", cx.text_of(value));
                    let report =
                        cx.report(stmt, "this block only yields a value, which the arrow can take directly");
                    if crate::decl::has_comment(node) {
                        report.emit();
                    } else {
                        report
                            .fix(
                                Applicability::Safe,
                                "write the value after the arrow",
                                vec![replace(node, text)],
                            )
                            .emit();
                    }
                }
                None => cx.report(node, "this `break` does nothing after `->`").emit(),
            }
        }
    }
}
