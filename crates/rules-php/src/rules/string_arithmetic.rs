use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ASSIGN_EXPR, BINARY_EXPR, PLUS, PLUS_EQ};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{operation, string_value};

/// `'Total: ' + $sum`: `+` adds numbers; strings are joined with `.`. A string that is not
/// numeric makes PHP 8 throw a `TypeError`, and older versions computed 0 plus the other
/// side. String literals that hold a number, such as `'1.5'`, are left alone.
pub(crate) struct StringArithmetic(RuleInfo);

impl StringArithmetic {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-arithmetic",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a string that is not a number is an operand of `+`",
        ))
    }
}

fn non_numeric(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty() && trimmed.parse::<f64>().is_err() && !trimmed.starts_with("0x")
}

impl Rule for StringArithmetic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let exprs: Vec<_> = [BINARY_EXPR, ASSIGN_EXPR].into_iter().flat_map(|k| cx.nodes_of(k)).collect();
        for expr in exprs {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.op.kind(), PLUS | PLUS_EQ) {
                continue;
            }
            let Some(text) =
                [op.left, op.right].into_iter().filter_map(string_value).find(|s| non_numeric(s))
            else {
                continue;
            };
            let shown: String = text.chars().take(30).collect();
            cx.report(expr, format!("the string '{shown}' is added with `+`"))
                .note("`+` adds numbers and fails on other strings; join strings with `.`")
                .emit();
        }
    }
}
