use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{DELETE_KW, NAME_REF, PREFIX_EXPR};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{one_line, recovered, unparen};

/// `delete x` where `x` is a variable: `delete` removes properties, not variables. In
/// strict code, which modules and classes always are, it is a syntax error; elsewhere it
/// does nothing and gives `false`. To drop a value, assign `undefined` or `null`.
///
/// The name must refer to a variable, function, class, parameter or import that the file
/// declares. Undeclared names are left alone, since deleting a global created by plain
/// assignment works in sloppy code.
pub(crate) struct DeleteVariable(RuleInfo);

impl DeleteVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "delete-variable",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`delete` is applied to a variable, which it cannot remove",
        ))
    }
}

impl Default for DeleteVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeleteVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PREFIX_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for expr in cx.nodes_of(PREFIX_EXPR) {
            if expr.child_token(DELETE_KW).is_none() {
                continue;
            }
            let Some(operand) = expr.first_child().map(unparen).filter(|o| o.kind() == NAME_REF) else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !matches!(scopes.resolve(operand), Target::Variable(_)) || recovered(expr) {
                continue;
            }
            let name = one_line(cx, operand);
            cx.report(expr, format!("`delete` cannot remove the variable `{name}`"))
                .note("in strict code this is a syntax error, and elsewhere it does nothing")
                .emit();
        }
    }
}
