use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{CLASS_BODY, METHOD_DECL};

use super::support::news_of;

/// `new ThreadLocal<T>() { protected T initialValue() { return ...; } }` declares a class
/// to supply a starting value. `ThreadLocal.withInitial(() -> ...)` does the same without
/// the class.
///
/// Reported is an anonymous subclass of `ThreadLocal` whose only member is `initialValue`.
///
/// Not reported where the build file names a Java before 8.
pub(crate) struct ThreadLocalSubclass(RuleInfo);

impl ThreadLocalSubclass {
    pub(crate) fn new() -> Self {
        Self(info(
            "thread-local-subclass",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an anonymous subclass of `ThreadLocal` only overrides `initialValue`, which `ThreadLocal.withInitial` takes as a lambda",
        ))
    }
}

impl Default for ThreadLocalSubclass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreadLocalSubclass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::before(cx, 8) {
            return;
        }
        let mut found = Vec::new();
        for expr in news_of(cx, &["ThreadLocal"]) {
            let Some(body) = expr.child(CLASS_BODY) else { continue };
            let mut members = body.children();
            if let (Some(only), None) = (members.next(), members.next())
                && only.kind() == METHOD_DECL
                && crate::decl::is_method(only, "initialValue", 0)
            {
                found.push(expr.child(tx0_java::kind::CLASS_TYPE).unwrap_or(expr));
            }
        }
        for expr in found {
            cx.report(expr, "`ThreadLocal.withInitial` supplies the starting value without a subclass")
                .emit();
        }
    }
}
