use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_diagnostics::{Applicability, Edit, Span};

use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// Since Java 16, `stream.toList()` collects into a list without a collector. It returns an
/// unmodifiable list, while `Collectors.toList()` makes no promise and in practice returns
/// an `ArrayList`, so code that later changes the list needs the collector.
///
/// The fix writes `toList()`; it is offered as a suggestion, since the list it returns
/// cannot be changed.
///
/// Files whose build file (`pom.xml`, `build.gradle` or `build.gradle.kts`) compiles for a
/// Java before 16 are left alone.
pub(crate) struct CollectToList(RuleInfo);

impl CollectToList {
    pub(crate) fn new() -> Self {
        Self(info(
            "collectors-to-list-call",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a stream is collected with `Collectors.toList()` where `Stream.toList()` does it directly",
        ))
    }
}

impl Default for CollectToList {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CollectToList {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        // `Stream.toList()` came with Java 16.
        if crate::version::before(cx, 16) {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["collect"]) {
            if call.receiver.is_none() || call.arg_count() != 1 {
                continue;
            }
            let Some(arg) = call.arguments().next().map(unparen) else { continue };
            let Some(inner) = Call::of(arg) else { continue };
            let collectors = inner
                .receiver
                .is_some_and(|r| r.kind() == tx0_java::kind::NAME_REF && r.text() == b"Collectors");
            if inner.named("toList") && inner.arg_count() == 0 && collectors {
                found.push((node, call.name.text_range().start, node.text_range().end));
            }
        }
        for (node, start, end) in found {
            let edit = Edit { span: Span::new(start, end), replacement: "toList()".to_owned() };
            // Without a known version, no fix writes what Java 8 would not compile.
            let fix = crate::version::at_least(cx, 16);
            let mut report = cx.report(node, "`Stream.toList()` collects into a list without a collector");
            if fix {
                report = report.fix(Applicability::Unsafe, "call toList()", vec![edit]);
            }
            report.emit();
        }
    }
}
