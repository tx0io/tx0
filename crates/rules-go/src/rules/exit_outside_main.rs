use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, IDENT, PACKAGE_CLAUSE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::called;

/// `log.Fatalf("bad config: %v", err)` in a library: the call ends the whole program, so a
/// caller cannot handle the error, deferred functions do not run, and tests of the package
/// stop. Libraries return errors and leave the decision to `main`.
///
/// Reported are calls of `os.Exit` and of `Fatal`, `Fatalf` and `Fatalln` of `log` in files
/// other than tests whose package is not `main`.
pub(crate) struct ExitOutsideMain(RuleInfo);

impl ExitOutsideMain {
    pub(crate) fn new() -> Self {
        Self(info(
            "exit-outside-main",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a package other than `main` ends the program instead of returning an error",
        ))
    }
}

impl Default for ExitOutsideMain {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExitOutsideMain {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with("_test.go") || !(cx.text().contains("Exit(") || cx.text().contains("Fatal")) {
            return;
        }
        let root = cx.tree().root();
        if root.child(PACKAGE_CLAUSE).and_then(|p| p.child_token(IDENT)).is_some_and(|n| n.text() == b"main")
        {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let shown = match called(&scopes, call) {
                Some((b"os", b"Exit")) => "os.Exit",
                Some((b"log", b"Fatal")) => "log.Fatal",
                Some((b"log", b"Fatalf")) => "log.Fatalf",
                Some((b"log", b"Fatalln")) => "log.Fatalln",
                _ => continue,
            };
            cx.report(call, format!("`{shown}` ends the program from a library"))
                .note("return an error and let `main` decide")
                .emit();
        }
    }
}
