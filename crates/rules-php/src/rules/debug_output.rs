use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::calls;

/// `var_dump($user)`, `print_r($request)` and `phpinfo()` left in code print internals
/// into the page: configuration, paths, and the contents of objects, which helps an
/// attacker and breaks the output. `print_r` and `var_export` with `true` as second
/// argument return the text instead and are left alone.
pub(crate) struct DebugOutput(RuleInfo);

impl DebugOutput {
    pub(crate) fn new() -> Self {
        Self(info(
            "debug-output",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-489"],
            "debugging output such as `var_dump` or `phpinfo` is printed",
        ))
    }
}

impl Rule for DebugOutput {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path().to_ascii_lowercase();
        if path.contains("test") || path.contains("debug") || path.contains("dump") {
            return;
        }
        let found: Vec<_> = calls(cx)
            .filter(|c| match c.name() {
                "var_dump" | "debug_zval_dump" | "phpinfo" | "debug_print_backtrace" => true,
                "print_r" | "var_export" => c.arg_count() == 1,
                _ => false,
            })
            .map(|c| (c.node, c.name().to_owned()))
            .collect();
        for (node, name) in found {
            cx.report(node, format!("`{name}` prints debugging output"))
                .note("remove it, or write to a log that only developers see")
                .emit();
        }
    }
}
