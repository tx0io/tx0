use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_python::kind::{ARG_LIST, CALL_EXPR, CLASS_DEF, FUNCTION_DEF, IDENT, NAME, PARAM, PARAMETERS};
use tx0_rule::{Context, Rule, Triggers, replace};

use crate::api::{arguments, builtin_callee};
use crate::scope::Scopes;

use super::info;

/// In a method, `super().method()` finds the class and the instance by itself;
/// `super(Child, self)` repeats them, and goes wrong silently when the class is renamed or
/// the method is copied to another class. Reported are calls of the builtin `super` with the
/// enclosing class and the method's first parameter as arguments. The fix removes them; it
/// is safe.
pub(crate) struct ExplicitSuperArguments(RuleInfo);

impl ExplicitSuperArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "explicit-super-arguments",
            Tier::Strict,
            Level::Note,
            &["style"],
            "`super` is given the class and instance that Python 3 fills in on its own",
        ))
    }
}

impl Default for ExplicitSuperArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExplicitSuperArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let args = arguments(call);
            let [class_arg, instance] = args.as_slice() else { continue };
            if call.first_child().is_none_or(|c| c.text() != b"super")
                || class_arg.kind() != NAME
                || instance.kind() != NAME
            {
                continue;
            }
            let Some(function) = call.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { continue };
            let Some(class) = function.ancestors().find(|a| a.kind() == CLASS_DEF) else { continue };
            if crate::defs::enclosing_class(function) != Some(class) {
                continue;
            }
            let first = function
                .child(PARAMETERS)
                .and_then(|p| p.children().next())
                .filter(|p| p.kind() == PARAM)
                .and_then(|p| p.child_token(IDENT));
            let same_class = class.child_token(IDENT).is_some_and(|n| n.text() == class_arg.text());
            if !same_class || first.is_none_or(|f| f.text() != instance.text()) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if builtin_callee(scopes, call) != Some("super") {
                continue;
            }
            let Some(list) = call.child(ARG_LIST) else { continue };
            cx.report(call, "`super()` finds the class and instance on its own")
                .fix(Applicability::Safe, "remove the arguments", vec![replace(list, "()")])
                .emit();
        }
    }
}
