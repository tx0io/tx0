use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::is_builtin_call;

/// `println("got here", n)`: the builtins `print` and `println` write to standard error
/// in a format the language does not promise to keep, and are meant for bootstrapping and
/// debugging the runtime. In a program they are usually a debugging line left behind;
/// `fmt` or `log` writes output on purpose.
///
/// Reported are calls of the predeclared `print` and `println` in files other than tests.
pub(crate) struct BuiltinPrint(RuleInfo);

impl BuiltinPrint {
    pub(crate) fn new() -> Self {
        Self(info(
            "builtin-print",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "the builtin `print` or `println` is called, which is meant for debugging",
        ))
    }
}

impl Default for BuiltinPrint {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BuiltinPrint {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with("_test.go") || !cx.text().contains("print") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            for name in ["print", "println"] {
                if is_builtin_call(&scopes, call, name) {
                    cx.report(call, format!("`{name}` writes to standard error for debugging"))
                        .note("write output with `fmt` or `log`")
                        .emit();
                }
            }
        }
    }
}
