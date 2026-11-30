use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{FIELD_ACCESS, NEW_EXPR};

use super::support::news_of;
use crate::syntax::unparen;

/// `new BufferedReader(new InputStreamReader(System.in))` is the classic way to read a line
/// from the console. Since Java 25, `IO.readln()` reads one without the setup, and with the
/// console's charset.
///
/// Reported is a `BufferedReader` created around an `InputStreamReader` of `System.in`.
///
/// Files whose build file (`pom.xml`, `build.gradle` or `build.gradle.kts`) compiles for a
/// Java before 25 are left alone.
pub(crate) struct ConsoleReaderBoilerplate(RuleInfo);

impl ConsoleReaderBoilerplate {
    pub(crate) fn new() -> Self {
        Self(info(
            "console-reader-boilerplate",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a reader is wrapped around `System.in` by hand to read lines, which `IO.readln` does directly",
        ))
    }
}

impl Default for ConsoleReaderBoilerplate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConsoleReaderBoilerplate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        // `IO.readln()` came with Java 25.
        if crate::version::before(cx, 25) {
            return;
        }
        let mut found = Vec::new();
        for outer in news_of(cx, &["BufferedReader"]) {
            let Some(args) = outer.child(tx0_java::kind::ARG_LIST) else { continue };
            let Some(inner) = args.first_child().map(unparen).filter(|i| i.kind() == NEW_EXPR) else {
                continue;
            };
            let reader = inner
                .child(tx0_java::kind::CLASS_TYPE)
                .and_then(tx0_syntax::SyntaxNode::last_token)
                .is_some_and(|t| t.text() == b"InputStreamReader");
            let console = inner
                .child(tx0_java::kind::ARG_LIST)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .map(unparen)
                .is_some_and(|s| s.kind() == FIELD_ACCESS && s.text() == b"System.in");
            if reader && console {
                found.push(outer);
            }
        }
        for node in found {
            cx.report(node, "`IO.readln()` reads a line from the console without this setup").emit();
        }
    }
}
