use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{
    ARRAY_EXPR, ARROW_FUNCTION, CALL_EXPR, LITERAL, NAME_REF, NEW_EXPR, OBJECT_EXPR, TAGGED_TEMPLATE_EXPR,
    TEMPLATE_EXPR,
};

use super::info;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{callee, recovered, unparen};

/// `"text"(x)`, `[a, b](0)`, `new (() => {})()`, `const f = () => 1; new f()`: calling a
/// literal throws a `TypeError`, and so does `new` with an arrow function, which has no
/// constructor. The first usually comes from a missing operator or semicolon between two
/// lines, the second from turning a function into an arrow.
///
/// Reported are calls and tagged templates of string, number, array, object and template
/// literals, and `new` with an arrow function, written in place or as a `const` of this
/// file.
pub(crate) struct CallOfNonFunction(RuleInfo);

impl CallOfNonFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "call-of-non-function",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a literal is called, or `new` is used with an arrow function, which throws",
        ))
    }
}

impl Default for CallOfNonFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CallOfNonFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [CALL_EXPR, TAGGED_TEMPLATE_EXPR] {
            for call in cx.nodes_of(kind) {
                let Some(target) = call.first_child().map(unparen) else { continue };
                let literal = [LITERAL, ARRAY_EXPR, OBJECT_EXPR, TEMPLATE_EXPR].contains(&target.kind())
                    && (target.kind() != LITERAL || crate::syntax::constant(target).is_some());
                if !literal || recovered(call) {
                    continue;
                }
                cx.report(call, "a literal is not a function, so this call throws").emit();
            }
        }
        let mut scopes = None;
        for new in cx.nodes_of(NEW_EXPR) {
            let Some(target) = callee(new) else { continue };
            let arrow = if target.kind() == ARROW_FUNCTION {
                true
            } else if target.kind() == NAME_REF {
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                let Target::Variable(var) = scopes.resolve(target) else { continue };
                let mut bindings = scopes.bindings(var);
                let (Some(binding), None) = (bindings.next(), bindings.next()) else { continue };
                binding.kind == BindingKind::Const
                    && binding.node.children().last().map(unparen).is_some_and(|v| v.kind() == ARROW_FUNCTION)
                    && !scopes.references(var).any(|r| r.access.writes())
            } else {
                false
            };
            if arrow && !recovered(new) {
                cx.report(new, "an arrow function cannot be called with `new`, so this throws").emit();
            }
        }
    }
}
