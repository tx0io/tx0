use tx0_cpp::kind::{
    AMP2, FUNCTION_DEF, NAME, PARAM, REFERENCE_DECLARATOR, TEMPLATE_DECL, TEMPLATE_PARAM_LIST, TYPE_PARAM,
};

use crate::cxx::std_calls;
use crate::facts::name_of;
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A parameter `T &&x` of a function template binds to lvalues as well as rvalues. `std::move(x)`
/// moves out of the caller's lvalue as if it were a temporary; `std::forward<T>(x)` keeps
/// lvalues as lvalues.
pub(crate) struct MoveOfForwardingReference(RuleInfo);

impl MoveOfForwardingReference {
    pub(crate) fn new() -> Self {
        Self(info(
            "move-of-forwarding-reference",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a forwarding reference is passed on with `std::move`, which moves from lvalues the caller still owns",
        ))
    }
}

impl Default for MoveOfForwardingReference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MoveOfForwardingReference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("&&") {
            return;
        }
        let scopes = Scopes::of(cx);
        for (call, _) in std_calls(cx, &["move"]) {
            let Some(arguments) = call.arguments() else { continue };
            let [moved] = arguments.as_slice() else { continue };
            let Some(decl) = scopes.decl_of(*moved) else { continue };
            if decl.node.kind() != PARAM {
                continue;
            }
            let rvalue = decl
                .declarator
                .is_some_and(|d| d.kind() == REFERENCE_DECLARATOR && d.child_token(AMP2).is_some());
            let type_name = decl
                .specifiers
                .filter(|s| s.child_tokens().next().is_none())
                .and_then(|s| s.child(tx0_cpp::kind::TYPEDEF_NAME));
            let Some(type_name) = type_name.filter(|_| rvalue) else { continue };
            // The type must be a template parameter of the function itself.
            let template = decl
                .node
                .ancestors()
                .find(|a| a.kind() == FUNCTION_DEF)
                .and_then(tx0_syntax::SyntaxNode::parent)
                .filter(|t| t.kind() == TEMPLATE_DECL);
            let own = template.and_then(|t| t.child(TEMPLATE_PARAM_LIST)).is_some_and(|list| {
                list.children()
                    .filter(|p| p.kind() == TYPE_PARAM)
                    .any(|p| p.child(NAME).is_some_and(|n| n.text() == type_name.text()))
            });
            if !own {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(
                call.call,
                format!("the forwarding reference `{name}` is moved, which also moves from lvalues"),
            )
            .note(format!("write `std::forward<{}>({name})`", String::from_utf8_lossy(type_name.text())))
            .emit();
        }
    }
}
