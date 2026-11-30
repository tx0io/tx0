use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, calls_named};
use crate::fixed::{Sink, is_fixed};

/// `eval(text)`, `exec(code)`: the builtins run a string as Python code with all the
/// rights of the program. When any part of the string comes from outside, whoever
/// controls it can run what they like (CWE-95). `ast.literal_eval` reads literals
/// safely, and a dict of functions covers most uses of names chosen at run time.
///
/// Calls whose code is fixed when the program is written, made of literals and numbers
/// alone, are left alone. Only the builtins are reported, not methods or functions of
/// the same name.
pub(crate) struct EvalExec(RuleInfo);

impl EvalExec {
    pub(crate) fn new() -> Self {
        Self(info(
            "eval-exec",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-95"],
            "`eval` or `exec` runs code that is not a literal",
        ))
    }
}

impl Default for EvalExec {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EvalExec {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let calls = calls_named(cx, &mut scopes, &["eval", "exec"]);
        let Some(scopes) = scopes.as_ref() else { return };
        for (call, name) in calls {
            let Some(args) = Args::of(call) else { continue };
            let Some(code) = args.get(0, "source") else { continue };
            if is_fixed(scopes, code, Sink::Code) {
                continue;
            }
            cx.report(call, format!("`{name}` runs code built at run time"))
                .note("if any part of it comes from outside, it can run anything; use `ast.literal_eval` for literals")
                .emit();
        }
    }
}
