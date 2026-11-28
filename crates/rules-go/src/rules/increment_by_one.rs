use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{ASSIGN_STMT, MINUS_EQ, PLUS_EQ};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::int_value;

/// `count += 1` says what the statement `count++` says, which is how Go code usually
/// steps a counter.
///
/// Reported are `x += 1` and `x -= 1` with a single target and the integer literal `1`.
/// The fix writes `x++` or `x--` and is safe.
pub(crate) struct IncrementByOne(RuleInfo);

impl IncrementByOne {
    pub(crate) fn new() -> Self {
        Self(info(
            "increment-by-one",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a variable is increased or decreased by 1 with an assignment where `++` or `--` says it",
        ))
    }
}

impl Default for IncrementByOne {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IncrementByOne {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("= 1") {
            return;
        }
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let step = if stmt.child_token(PLUS_EQ).is_some() {
                "++"
            } else if stmt.child_token(MINUS_EQ).is_some() {
                "--"
            } else {
                continue;
            };
            let sides: Vec<_> = stmt.children().collect();
            let [target, value] = sides[..] else { continue };
            if target.children().count() != 1 || value.children().count() != 1 {
                continue;
            }
            if value.first_child().and_then(int_value) != Some(1) || value.text() != b"1" {
                continue;
            }
            let replacement = format!("{}{step}", cx.text_of(target));
            let range = stmt.text_range();
            cx.report(stmt, format!("`{replacement}` says this"))
                .fix(
                    Applicability::Safe,
                    format!("write `{replacement}`"),
                    vec![Edit { span: Span::new(range.start, range.end), replacement: replacement.clone() }],
                )
                .emit();
        }
    }
}
