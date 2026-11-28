use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::ANNOTATION;

use super::facts::annotation_simple_name;

/// `@SuppressWarnings` hides the warnings of the compiler and other tools for a whole
/// declaration, including ones that appear later in code nobody looked at. Listing where
/// it is used helps to review whether each one is still needed.
///
/// Reported is every `@SuppressWarnings`.
pub(crate) struct SuppressedWarnings(RuleInfo);

impl SuppressedWarnings {
    pub(crate) fn new() -> Self {
        Self(info(
            "suppressed-warnings",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "compiler warnings are switched off with @SuppressWarnings",
        ))
    }
}

impl Default for SuppressedWarnings {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SuppressedWarnings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ANNOTATION])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for annotation in cx.nodes_of(ANNOTATION) {
            if annotation_simple_name(annotation) == Some(b"SuppressWarnings") {
                found.push((annotation, "warnings are switched off for this declaration"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
