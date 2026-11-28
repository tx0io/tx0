use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{TEMPLATE_EXPR, TEMPLATE_HEAD};

use super::{info, testing};

/// Jest and Vitest write inline snapshots back into the test file. A snapshot that is a
/// template with `${...}` is not a fixed text: the comparison depends on the values
/// substituted, and updating the snapshot replaces the expression with its current value.
///
/// Reported are `toMatchInlineSnapshot` and `toThrowErrorMatchingInlineSnapshot` calls whose
/// argument is a template with substitutions.
pub(crate) struct InterpolatedInlineSnapshot(RuleInfo);

impl InterpolatedInlineSnapshot {
    pub(crate) fn new() -> Self {
        Self(info(
            "interpolated-inline-snapshot",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an inline snapshot is written as a template with substitutions, which the snapshot updater cannot keep",
        ))
    }
}

impl Default for InterpolatedInlineSnapshot {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InterpolatedInlineSnapshot {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::expects(cx) {
            if !matches!(
                found.matcher(),
                Some("toMatchInlineSnapshot" | "toThrowErrorMatchingInlineSnapshot")
            ) {
                continue;
            }
            let interpolated = found.matcher_args().iter().any(|a| {
                a.kind() == TEMPLATE_EXPR && a.first_token().is_some_and(|t| t.kind() == TEMPLATE_HEAD)
            });
            if interpolated {
                cx.report(
                    found.end,
                    "this inline snapshot has substitutions, which updating the snapshot replaces",
                )
                .emit();
            }
        }
    }
}
