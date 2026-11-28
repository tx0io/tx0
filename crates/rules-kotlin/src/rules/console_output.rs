use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `println` and `System.out.println` write where nobody may be looking, cannot be filtered
/// by level and interleave with other output. Files with a `main` function, scripts and
/// code in source sets for samples are left out, as printing is their purpose.
pub(crate) struct ConsoleOutput(RuleInfo);

impl ConsoleOutput {
    pub(crate) fn new() -> Self {
        Self(info(
            "console-output",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "code prints to standard output or standard error instead of using a logger",
        ))
    }
}

impl Default for ConsoleOutput {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConsoleOutput {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path();
        if std::path::Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("kts"))
            || cx.nodes_of(FUN_DECL).any(|f| name_of(f) == Some("main"))
        {
            return;
        }
        if ["/sample", "/example", "/demo", "/benchmark", "/buildSrc/", "/build-logic/"]
            .iter()
            .any(|d| path.contains(d))
        {
            return;
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let printing = match call.name() {
                Some("println" | "print") => {
                    call.callee.kind() == NAME_REF
                        || call.receiver().is_some_and(|r| names(r, "System.out") || names(r, "System.err"))
                }
                _ => false,
            };
            if !printing {
                continue;
            }
            cx.report(call.callee, format!("`{}` writes to the console", one_line(call.callee)))
                .note("use a logger")
                .emit();
        }
    }
}
