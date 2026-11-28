use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{
    ANNOTATION, EXPR_STMT, METHOD_DECL, MODIFIERS, RETURN_STMT, SUPER_EXPR, SYNCHRONIZED_KW,
};

use crate::decl;
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// An override whose body is `return super.save(item);` with its own parameters does what
/// the inherited method does already. It adds a method to read and keep in step with the
/// parent, and nothing else.
///
/// Reported is a method marked `@Override` without other annotations or `synchronized`,
/// whose body is a single call of the same method on `super` with its own parameters in
/// order.
pub(crate) struct PassThroughOverride(RuleInfo);

impl PassThroughOverride {
    pub(crate) fn new() -> Self {
        Self(info(
            "pass-through-override",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a method overrides another only to call it with the same arguments",
        ))
    }
}

impl Default for PassThroughOverride {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PassThroughOverride {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let annotations: Vec<_> = method
                .child(MODIFIERS)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|a| a.kind() == ANNOTATION)
                .collect();
            if annotations.len() != 1
                || !decl::annotated(method, "Override")
                || decl::has_modifier(method, SYNCHRONIZED_KW)
            {
                continue;
            }
            let Some(body) = decl::body(method) else { continue };
            let statements: Vec<_> = body.children().collect();
            let [stmt] = statements.as_slice() else { continue };
            if (stmt.kind() != RETURN_STMT && stmt.kind() != EXPR_STMT) || decl::has_own_line_comment(body) {
                continue;
            }
            let Some(call) = stmt.first_child().map(unparen).and_then(Call::of) else { continue };
            let params = decl::parameters(method);
            let same_name = Some(call.name.text()) == decl::name(method);
            let on_super = call.receiver.is_some_and(|r| r.kind() == SUPER_EXPR && r.first_child().is_none());
            let same_args = call.arg_count() == params.len()
                && call
                    .arguments()
                    .zip(&params)
                    .all(|(a, p)| scopes.variable_of(a).is_some_and(|v| v.node == *p));
            if same_name && on_super && same_args {
                found.push((
                    method.child(tx0_java::kind::NAME).unwrap_or(method),
                    "this override only calls the method it overrides",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
