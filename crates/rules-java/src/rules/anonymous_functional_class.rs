use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{CLASS_BODY, METHOD_CALL, METHOD_DECL, SUPER_EXPR, THIS_EXPR};

use super::support::news_of;
use crate::syntax::Call;

/// An anonymous class that only implements `Runnable.run` or `Comparator.compare` wraps a
/// few lines of code in a class declaration. A lambda says the same and does not hide which
/// `this` the code means.
///
/// Reported is an anonymous class of `Runnable`, `Callable`, `Comparator`, `Supplier`,
/// `Consumer`, `BiConsumer`, `Function`, `BiFunction`, `Predicate`, `BiPredicate`,
/// `UnaryOperator`, `BinaryOperator`, `ThreadFactory`, `FileFilter` or `FilenameFilter`
/// whose only member is one method, which neither uses `this` nor `super` nor calls itself.
///
/// Not reported where the build file names a Java before 8.
pub(crate) struct AnonymousFunctionalClass(RuleInfo);

impl AnonymousFunctionalClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "anonymous-functional-class",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an anonymous class implements a functional interface of the JDK with its one method, which a lambda writes without the class",
        ))
    }
}

impl Default for AnonymousFunctionalClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AnonymousFunctionalClass {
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
        let interfaces = [
            "Runnable",
            "Callable",
            "Comparator",
            "Supplier",
            "Consumer",
            "BiConsumer",
            "Function",
            "BiFunction",
            "Predicate",
            "BiPredicate",
            "UnaryOperator",
            "BinaryOperator",
            "ThreadFactory",
            "FileFilter",
            "FilenameFilter",
        ];
        let mut found = Vec::new();
        for expr in news_of(cx, &interfaces) {
            let Some(body) = expr.child(CLASS_BODY) else { continue };
            let mut members = body.children();
            let (Some(method), None) = (members.next(), members.next()) else { continue };
            if method.kind() != METHOD_DECL || method.child(tx0_java::kind::TYPE_PARAMS).is_some() {
                continue;
            }
            let Some(name) = crate::decl::name(method) else { continue };
            let uses_self = method.descendants().any(|d| {
                (d.kind() == THIS_EXPR && d.first_child().is_none())
                    || d.kind() == SUPER_EXPR
                    || (d.kind() == METHOD_CALL
                        && Call::of(d).is_some_and(|c| c.receiver.is_none() && c.name.text() == name))
            });
            if !uses_self {
                found.push(expr.child(tx0_java::kind::CLASS_TYPE).unwrap_or(expr));
            }
        }
        for expr in found {
            cx.report(expr, "this anonymous class only implements one method, which a lambda would do")
                .emit();
        }
    }
}
