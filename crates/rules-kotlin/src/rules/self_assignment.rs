use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::scope::VarKind;
use crate::syntax::*;

/// `count = count` or `this.name = this.name` changes nothing, which usually means that the
/// right side was meant to be something else, such as a parameter of the same name.
///
/// Reported for local variables and parameters, and for properties declared in the file without
/// a custom setter. Other properties are left alone, since assigning one may run a setter on
/// purpose, as `view.layoutParams = view.layoutParams` does on Android.
pub(crate) struct SelfAssignment(RuleInfo);

impl SelfAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assignment writes back the value the variable already holds",
        ))
    }
}

impl Default for SelfAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(ASSIGNMENT) {
            if operator(node).is_none_or(|op| op.kind() != EQ) {
                continue;
            }
            let Some((target, value)) = operands(node) else { continue };
            let value = unparen(value);
            if !same_tokens(target, value) || !scopes.same_var(target, value) {
                continue;
            }
            let Some(var) = scopes.var_of(target) else { continue };
            if var.kind == VarKind::Property || var.kind == VarKind::TopLevel {
                let decl = scopes.node(var.decl);
                let setter =
                    decl.children().any(|c| c.kind() == PROPERTY_ACCESSOR && c.child_token(SET_KW).is_some());
                if setter || decl.kind() != PROPERTY_DECL && decl.kind() != PARAM {
                    continue;
                }
            }
            cx.report(node, format!("`{}` is assigned to itself", one_line(target))).emit();
        }
    }
}
