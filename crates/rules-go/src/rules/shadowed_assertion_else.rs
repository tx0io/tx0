use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, EXPR_LIST, IF_STMT, NAME, SHORT_VAR_DECL, TYPE_ASSERT_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{If, unparen};

/// ```go
/// if v, ok := v.(fmt.Stringer); ok {
///     return v.String()
/// } else {
///     return fmt.Sprint(v)
/// }
/// ```
/// The new `v` of the `if` statement is in scope in the `else` branch too, where the
/// assertion has failed, so it holds the zero value of the asserted type, here a nil
/// interface, rather than the original value.
///
/// Reported is the first use, in an `else` branch, of a variable that the `if` statement
/// declares from a two-valued type assertion of a variable of the same name, when the
/// condition is the plain `ok` variable.
pub(crate) struct ShadowedAssertionElse(RuleInfo);

impl ShadowedAssertionElse {
    pub(crate) fn new() -> Self {
        Self(info(
            "shadowed-assertion-else",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the `else` branch of a type assertion uses the new variable, which holds a zero value there",
        ))
    }
}

impl Default for ShadowedAssertionElse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShadowedAssertionElse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(parts) = If::of(stmt) else { continue };
            let (Some(init), Some(otherwise)) = (parts.init, parts.otherwise) else { continue };
            if init.kind() != SHORT_VAR_DECL || otherwise.kind() != BLOCK {
                continue;
            }
            let lists: Vec<_> = init.children().filter(|n| n.kind() == EXPR_LIST).collect();
            let [targets, values] = lists.as_slice() else { continue };
            let targets: Vec<_> = targets.children().collect();
            let values: Vec<_> = values.children().map(unparen).collect();
            let ([value, ok], [assertion]) = (targets.as_slice(), values.as_slice()) else { continue };
            if assertion.kind() != TYPE_ASSERT_EXPR {
                continue;
            }
            let Some(operand) = assertion.first_child().map(unparen) else { continue };
            let condition = unparen(parts.condition);
            let shadows = operand.kind() == NAME && value.kind() == NAME && operand.text() == value.text();
            if !shadows || condition.kind() != NAME || condition.text() != ok.text() {
                continue;
            }
            let declared = scopes.resolve(*value);
            if !matches!(declared, Target::Decl(_)) {
                continue;
            }
            let used = otherwise
                .descendants()
                .find(|n| n.kind() == NAME && n.text() == value.text() && scopes.resolve(*n) == declared);
            let Some(used) = used else { continue };
            let name = String::from_utf8_lossy(value.text()).into_owned();
            cx.report(
                used,
                format!("`{name}` here is the zero value of the failed assertion, not the original `{name}`"),
            )
            .note("give the asserted value another name to keep the original in scope")
            .emit();
        }
    }
}
