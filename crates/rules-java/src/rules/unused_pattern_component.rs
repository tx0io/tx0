use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{NAME, RECORD_PATTERN, TYPE_PATTERN, UNDERSCORE};

use crate::scope::Scopes;

/// `case Point(int x, int y) -> x` binds `y` for nothing. Since Java 22, `_` matches a
/// component without naming it, and shows the reader which parts matter.
///
/// Reported is a type pattern inside a record pattern whose variable is never read.
///
/// Files whose build file (`pom.xml`, `build.gradle` or `build.gradle.kts`) compiles for a
/// Java before 22 are left alone.
pub(crate) struct UnusedPatternComponent(RuleInfo);

impl UnusedPatternComponent {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-pattern-component",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a component of a record pattern is bound to a variable that is never used, where `_` would say it is ignored",
        ))
    }
}

impl Default for UnusedPatternComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedPatternComponent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        // `_` came with Java 22.
        if crate::version::before(cx, 22) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for record in cx.nodes_of(RECORD_PATTERN) {
            for component in record.children().filter(|c| c.kind() == TYPE_PATTERN) {
                let Some(name) = component.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) else {
                    continue;
                };
                if name.kind() == UNDERSCORE || name.text() == b"_" {
                    continue;
                }
                let Some(var) = scopes.variables().find(|v| v.name == name) else { continue };
                if scopes.references(var).next().is_none() {
                    found.push(component);
                }
            }
        }
        for component in found {
            cx.report(component, "this component is bound but never used; `_` would ignore it").emit();
        }
    }
}
