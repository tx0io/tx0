use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, PACKAGE_DECL};

use super::facts::annotations_named;

/// `@SpringBootApplication` and `@ComponentScan` scan the package of their class and all
/// packages below it. In the default package that is every class of every jar, which makes
/// start-up slow or fails with conflicting beans, as the Spring Boot reference warns.
///
/// Reported is a class with one of these annotations in a file without a package
/// declaration.
pub(crate) struct SpringAppDefaultPackage(RuleInfo);

impl SpringAppDefaultPackage {
    pub(crate) fn new() -> Self {
        Self(info(
            "spring-app-default-package",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a Spring Boot application class is in the default package, so component scanning reads every class on the class path",
        ))
    }
}

impl Default for SpringAppDefaultPackage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SpringAppDefaultPackage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        if cx.nodes_of(PACKAGE_DECL).next().is_some() {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            for annotation in annotations_named(class, &["SpringBootApplication", "ComponentScan"]) {
                found.push((annotation, "in the default package this scans every class on the class path"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
