use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{INTERPOLATED_STRING, INTERPOLATION};
use tx0_rule::{Context, Rule};

use super::info;

/// `$"Done"` is the same as `"Done"`; the `$` suggests values that are not there, and may
/// have been left when the holes were removed.
pub(crate) struct InterpolationWithoutHoles(RuleInfo);

impl InterpolationWithoutHoles {
    pub(crate) fn new() -> Self {
        Self(info(
            "interpolation-without-holes",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an interpolated string has no holes",
        ))
    }
}

impl Default for InterpolationWithoutHoles {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InterpolationWithoutHoles {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for string in cx.nodes_of(INTERPOLATED_STRING) {
            if string.children().any(|c| c.kind() == INTERPOLATION) {
                continue;
            }
            cx.report(string, "this interpolated string has no holes").emit();
        }
    }
}
