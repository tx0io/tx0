use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{ANNOTATION, ANNOTATION_ARGS};

/// Since Java 9, `@Deprecated(since = "2.3", forRemoval = true)` records when a declaration
/// was deprecated and whether it will go. Without them, every caller has to guess how
/// urgent a migration is.
///
/// Reported is a `@Deprecated` annotation without arguments.
///
/// Not reported where the build file names a Java before 9.
pub(crate) struct DeprecatedWithoutDetails(RuleInfo);

impl DeprecatedWithoutDetails {
    pub(crate) fn new() -> Self {
        Self(info(
            "deprecated-without-details",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "`@Deprecated` is used without `since` or `forRemoval`, so readers cannot tell how old the deprecation is or whether removal is planned",
        ))
    }
}

impl Default for DeprecatedWithoutDetails {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeprecatedWithoutDetails {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::before(cx, 9) {
            return;
        }
        let mut found = Vec::new();
        for annotation in cx.nodes_of(ANNOTATION) {
            if super::facts::annotation_simple_name(annotation) == Some(b"Deprecated")
                && annotation.child(ANNOTATION_ARGS).is_none_or(|a| a.first_child().is_none())
            {
                found.push(annotation);
            }
        }
        for annotation in found {
            cx.report(annotation, "this deprecation says neither since when nor whether removal is planned")
                .emit();
        }
    }
}
