use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{angular, info};

/// Angular calls the `transform` method of a pipe. Implementing `PipeTransform` makes the
/// compiler check that the method exists with the right name and signature.
///
/// Reported are classes decorated with `@Pipe` that do not list `PipeTransform` in
/// `implements`.
pub(crate) struct PipeMissingInterface(RuleInfo);

impl PipeMissingInterface {
    pub(crate) fn new() -> Self {
        Self(info(
            "pipe-missing-interface",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an `@Pipe` class leaves `PipeTransform` out of its `implements` list",
        ))
    }
}

impl Default for PipeMissingInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PipeMissingInterface {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in angular::classes(cx) {
            if class.kind != "Pipe" {
                continue;
            }
            if !class.implements().iter().any(|i| i.ends_with(b"PipeTransform")) {
                let target = class.class.child(tx0_ts::kind::NAME).unwrap_or(class.class);
                cx.report(target, "this pipe does not implement `PipeTransform`").emit();
            }
        }
    }
}
