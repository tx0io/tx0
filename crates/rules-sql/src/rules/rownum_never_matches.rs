use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{BINARY_EXPR, EQ, GT, GT_EQ, NAME_REF};

use super::info;
use crate::syntax::{binary, integer};

/// `WHERE ROWNUM > 1` or `ROWNUM = 2` matches no row: Oracle gives the first candidate row
/// the number 1, it fails the test, so the next candidate is number 1 again, and so on.
pub(crate) struct RownumNeverMatches(RuleInfo);

impl RownumNeverMatches {
    pub(crate) fn new() -> Self {
        Self(info(
            "rownum-never-matches",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a test such as `ROWNUM > 1` or `ROWNUM = 2` can never be true",
        ))
    }
}

impl Default for RownumNeverMatches {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RownumNeverMatches {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            if b.left.kind() != NAME_REF || !b.left.text().eq_ignore_ascii_case(b"rownum") {
                continue;
            }
            let Some(value) = integer(b.right) else { continue };
            let never = match b.op.kind() {
                k if k == GT => value >= 1,
                k if k == GT_EQ || k == EQ => value > 1,
                _ => false,
            };
            if never {
                super::report(
                    cx,
                    node,
                    "`ROWNUM` starts at 1 for every candidate row, so this is never true",
                )
                .emit();
            }
        }
    }
}
