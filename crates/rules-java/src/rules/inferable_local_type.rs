use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{CLASS_BODY, CLASS_TYPE, DECLARATOR, FOR_INIT, LOCAL_VAR_DECL, NEW_EXPR};
use tx0_rule::replace;

use crate::syntax::{same_tokens, unparen};

/// `StringBuilder text = new StringBuilder();` names the class twice on one line. With
/// `var`, available since Java 10, the instance creation alone says it.
///
/// Reported is a local variable declared alone with a class type written exactly as in the
/// instance creation that initializes it, without an anonymous class body. The fix writes
/// `var`; it is a suggestion, since it needs Java 10.
///
/// Files whose build file (`pom.xml`, `build.gradle` or `build.gradle.kts`) compiles for a
/// Java before 10 are left alone.
pub(crate) struct InferableLocalType(RuleInfo);

impl InferableLocalType {
    pub(crate) fn new() -> Self {
        Self(info(
            "inferable-local-type",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a local variable repeats the type of the object it is initialized with, which `var` would infer",
        ))
    }
}

impl Default for InferableLocalType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InferableLocalType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        // `var` came with Java 10.
        if crate::version::before(cx, 10) {
            return;
        }
        let mut found = Vec::new();
        for local in cx.nodes_of(LOCAL_VAR_DECL) {
            if local.parent().is_some_and(|p| p.kind() == FOR_INIT) {
                continue;
            }
            let Some(ty) = local.child(CLASS_TYPE) else { continue };
            let mut declarators = local.children().filter(|c| c.kind() == DECLARATOR);
            let (Some(declarator), None) = (declarators.next(), declarators.next()) else { continue };
            if declarator.child(tx0_java::kind::DIMS).is_some() {
                continue;
            }
            let Some(init) = super::support::initializer(declarator).map(unparen) else { continue };
            if init.kind() != NEW_EXPR || init.child(CLASS_BODY).is_some() {
                continue;
            }
            if init.child(CLASS_TYPE).is_some_and(|created| same_tokens(created, ty))
                && init.child(tx0_java::kind::TYPE_ARGS).is_none()
            {
                found.push(ty);
            }
        }
        // Without a known version, no fix writes what Java 8 would not compile.
        let fix = crate::version::at_least(cx, 10);
        for ty in found {
            let mut report =
                cx.report(ty, "this type repeats the class of the instance created; `var` would infer it");
            if fix {
                report = report.fix(
                    Applicability::Unsafe,
                    "declare the variable with var",
                    vec![replace(ty, "var")],
                );
            }
            report.emit();
        }
    }
}
