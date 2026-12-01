use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{INTERPOLATED_STRING, INTERPOLATION};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, replace};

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
            let written = String::from_utf8_lossy(string.text()).into_owned();
            // Without `$`, `{{` and `}}` would stay doubled, and raw strings count their `$`.
            let plain = !written.contains("{{") && !written.contains("}}") && !written.contains("\"\"\"");
            let mut report = cx.report(string, "this interpolated string has no holes");
            if plain
                && written.matches('$').count() >= 1
                && (written.starts_with('$') || written.starts_with("@$"))
            {
                let replacement = written.replacen('$', "", 1);
                report =
                    report.fix(Applicability::Safe, "remove the `$`", vec![replace(string, replacement)]);
            }
            report.emit();
        }
    }
}
