use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{FOR_STMT, PAREN_EXPR, SEQUENCE_EXPR};

use super::info;

/// The comma operator evaluates expressions one after another and keeps the last value, as
/// in `return a(), b;`. It hides statements inside an expression, and is easily mistaken
/// for a list of arguments or array elements.
///
/// The head of a `for` statement, where `i++, j--` is the usual way to step two counters,
/// is left alone, and so is `(0, f)()`, the idiom that calls a function without a `this`.
pub(crate) struct CommaSequence(RuleInfo);

impl CommaSequence {
    pub(crate) fn new() -> Self {
        Self(info(
            "comma-sequence",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the comma operator joins expressions outside a for head",
        ))
    }
}

impl Default for CommaSequence {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommaSequence {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SEQUENCE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for sequence in cx.nodes_of(SEQUENCE_EXPR) {
            let parent = sequence.parent();
            if parent.is_some_and(|p| p.kind() == FOR_STMT) {
                continue;
            }
            let first_is_zero = sequence.first_child().is_some_and(|f| f.text() == b"0");
            let parts = sequence.children().count();
            if first_is_zero && parts == 2 && parent.is_some_and(|p| p.kind() == PAREN_EXPR) {
                continue;
            }
            cx.report(sequence, "the comma operator joins these expressions").emit();
        }
    }
}
