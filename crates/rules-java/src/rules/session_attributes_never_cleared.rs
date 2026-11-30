use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, METHOD_CALL};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::annotations_named;
use super::info;
use crate::syntax::Call;

/// `@SessionAttributes` on a Spring MVC controller keeps the named model attributes in the
/// HTTP session between requests, until a handler calls `SessionStatus.setComplete()`. A
/// controller that never calls it leaves them there for the rest of the session: memory
/// grows with every user, and a later form starts from the stale object of an earlier one.
///
/// Reported is the `@SessionAttributes` annotation of a class in which no code calls
/// `setComplete()`.
pub(crate) struct SessionAttributesNeverCleared(RuleInfo);

impl SessionAttributesNeverCleared {
    pub(crate) fn new() -> Self {
        Self(info(
            "session-attributes-never-cleared",
            Tier::Strict,
            Level::Warning,
            &["bug", "resources"],
            "a Spring controller keeps model attributes in the session but never calls `setComplete()` to remove them",
        ))
    }
}

impl Default for SessionAttributesNeverCleared {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SessionAttributesNeverCleared {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL]).tokens(&["SessionAttributes"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let Some(annotation) = annotations_named(class, &["SessionAttributes"]).into_iter().next() else {
                continue;
            };
            let completes = class
                .descendants()
                .filter(|d| d.kind() == METHOD_CALL)
                .any(|d| Call::of(d).is_some_and(|c| c.named("setComplete")));
            if !completes {
                found.push(annotation);
            }
        }
        for annotation in found {
            cx.report(
                annotation,
                "these session attributes are never removed: no handler calls `setComplete()`",
            )
            .note("call `SessionStatus.setComplete()` in the handler that finishes the form")
            .emit();
        }
    }
}
