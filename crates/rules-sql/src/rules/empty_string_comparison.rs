use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{BINARY_EXPR, EQ, GT, GT_EQ, LT, LT_EQ, NEQ};

use super::info;
use crate::syntax::{binary, dialect, string_value};

/// In Oracle, `x = ''` is never true: Oracle stores the empty string as NULL, so the
/// comparison is a comparison with NULL. `x IS NULL` is what finds empty values.
pub(crate) struct EmptyStringComparison(RuleInfo);

impl EmptyStringComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-string-comparison",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a value is compared with `''`, which Oracle treats as NULL, so the comparison is never true",
        ))
    }
}

impl Default for EmptyStringComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyStringComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::PlSql {
            return;
        }
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            if ![EQ, NEQ, LT, GT, LT_EQ, GT_EQ].contains(&b.op.kind()) {
                continue;
            }
            let empty = |n| string_value(n).is_some_and(|v| v.is_empty());
            if empty(b.left) || empty(b.right) {
                super::report(
                    cx,
                    node,
                    "Oracle reads `''` as NULL, so this comparison is never true; use `IS NULL`",
                )
                .emit();
            }
        }
    }
}
