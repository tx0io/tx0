use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{calls_named, keyword};

use super::info;

/// `validate_indices` of `tf.gather` has no effect: indices are always checked on the CPU and
/// never on a GPU, whatever it says. Passing it suggests a check that does not happen.
pub(crate) struct TfGatherValidateIndices(RuleInfo);

impl TfGatherValidateIndices {
    pub(crate) fn new() -> Self {
        Self(info(
            "tf-gather-validate-indices",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "`tf.gather` is given `validate_indices`, an argument TensorFlow deprecated and ignores",
        ))
    }
}

impl Default for TfGatherValidateIndices {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TfGatherValidateIndices {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("validate_indices") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["tensorflow.gather", "tensorflow.compat.v1.gather"]) {
            if let Some(value) = keyword(call, b"validate_indices") {
                let arg = value.parent().unwrap_or(value);
                cx.report(arg, "`validate_indices` is ignored by `tf.gather`").emit();
            }
        }
    }
}
