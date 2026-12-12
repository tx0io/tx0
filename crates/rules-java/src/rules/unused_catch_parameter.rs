use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{CATCH_CLAUSE, NAME, PARAM};

/// A named exception parameter that is never read leaves the reader wondering whether
/// handling it was forgotten. Since Java 22, `catch (IOException _)` says that it is
/// ignored on purpose.
///
/// Reported is a `catch` parameter other than `_` that the clause never reads.
///
/// Only files whose build file (`pom.xml`, `build.gradle` or `build.gradle.kts`) is known
/// to compile for Java 22 or later are checked: before, `_` does not compile, and a version
/// set in a parent build file or a toolchain is often not seen.
pub(crate) struct UnusedCatchParameter(RuleInfo);

impl UnusedCatchParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-caught-exception",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the exception caught by a `catch` clause is named but never used, where `_` would say it is ignored on purpose",
        ))
    }
}

impl Default for UnusedCatchParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedCatchParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        // `_` came with Java 22.
        if !crate::version::at_least(cx, 22) {
            return;
        }
        let occurrences = super::support::Occurrences::of(cx);
        let text = cx.tree().text();
        let mut found = Vec::new();
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(name) =
                clause.child(PARAM).and_then(|p| p.child(NAME)).and_then(tx0_syntax::SyntaxNode::first_token)
            else {
                continue;
            };
            if name.text() == b"_" {
                continue;
            }
            let range = clause.text_range();
            if occurrences.count_in(text, name.text(), range.start, range.end) <= 1 {
                found.push(clause.child(PARAM).unwrap_or(clause));
            }
        }
        for param in found {
            cx.report(param, "this exception is never used; `_` would say so").emit();
        }
    }
}
