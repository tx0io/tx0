use tx0_c::kind::{BINARY_EXPR, EQ2, GT, NAME_REF, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};

use super::{as_written, info, library_function};
use crate::facts::constant;
use crate::scope::Scopes;
use crate::syntax::{Call, operation, unparen};

/// `if (strlen(name) == 0)`: `strlen` walks the whole string to count it, where whether
/// it is empty depends on the first character only. `name[0] == '\0'` answers in one step.
/// The fix writes that when the string is a plain name.
pub(crate) struct StrlenEmptinessTest(RuleInfo);

impl StrlenEmptinessTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "strlen-emptiness-test",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "`strlen` measures a whole string only to compare the length with zero",
        ))
    }
}

impl Default for StrlenEmptinessTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StrlenEmptinessTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"strlen") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let empty = match op.op() {
                k if k == EQ2 => true,
                k if k == NEQ || k == GT => false,
                _ => continue,
            };
            if constant(op.right) != Some(0) || op.right.kind() != tx0_c::kind::LITERAL {
                continue;
            }
            let Some(call) = Call::of(unparen(op.left)).filter(|c| c.name() == b"strlen") else { continue };
            let Some(args) = call.arguments() else { continue };
            let [string] = args.as_slice() else { continue };
            if !as_written(&scopes, expr) {
                continue;
            }
            let mut report = cx.report(expr, "only the first character decides whether a string is empty");
            let string = unparen(*string);
            if string.kind() == NAME_REF {
                let name = String::from_utf8_lossy(string.text());
                let test = if empty { "==" } else { "!=" };
                report = report.fix(
                    Applicability::Safe,
                    "test the first character",
                    vec![replace(expr, format!("{name}[0] {test} '\\0'"))],
                );
            }
            report.note("test the first character against '\\0' instead of measuring the string").emit();
        }
    }
}
