use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ARG, ARROW_BODY, BLOCK, EXPLICIT_INTERFACE, EXPR_STMT, METHOD_DECL, NAME, PARAM, PARAM_LIST, RETURN_STMT,
    THIS_EXPR, TYPE_ARGS, TYPE_PARAMS,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, enclosing_type, has_word_modifier, intrinsic, name, unparen};

/// A method whose whole body is `return Find(id);`, calling itself with its own parameters
/// unchanged, can only recurse until the stack overflows. It usually was meant to call an
/// overload or the same method on another object. Overloads cannot be told apart from the
/// same method without types, so only calls with exactly the method's parameters, in order,
/// and no receiver other than `this` are reported.
pub(crate) struct RecursiveMethod(RuleInfo);

impl RecursiveMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "recursive-method",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a method calls itself with the same arguments on every path, which recurses forever",
        ))
    }
}

impl Default for RecursiveMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RecursiveMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(METHOD_DECL) {
            if intrinsic(decl)
                || decl.child(EXPLICIT_INTERFACE).is_some()
                || decl.child(TYPE_PARAMS).is_some()
            {
                continue;
            }
            let Some(name) = name(decl) else { continue };
            // The cheap tests first: a body of one call of the method's own name.
            let Some(expr) = only_expression(decl) else { continue };
            let Some(call) = Call::of(unparen(expr)) else { continue };
            if call.name.text() != name || call.receiver.is_some_and(|r| r.kind() != THIS_EXPR) {
                continue;
            }
            // With overloads, the call may mean another one.
            let overloaded = decl.parent().is_some_and(|body| {
                body.children()
                    .filter(|m| m.kind() == METHOD_DECL && m.child(NAME).is_some_and(|n| n.text() == name))
                    .count()
                    > 1
            });
            let partial = enclosing_type(decl).is_some_and(|t| has_word_modifier(t, "partial"));
            if overloaded || partial {
                continue;
            }
            let params: Vec<Vec<u8>> = decl
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .filter_map(|p| p.child(NAME).map(|n| n.text().to_vec()))
                .collect();
            let callee = call.node.first_child();
            if callee.is_some_and(|c| c.child(TYPE_ARGS).is_some()) {
                continue;
            }
            let args: Vec<SyntaxNode<'_>> = call.args.children().filter(|a| a.kind() == ARG).collect();
            let same = args.len() == params.len()
                && args.iter().zip(&params).all(|(a, p)| {
                    a.child_tokens().next().is_none()
                        && a.first_child().is_some_and(|v| v.text() == p.as_slice())
                });
            if same {
                let shown = String::from_utf8_lossy(name).into_owned();
                cx.report(
                    call.node,
                    format!("`{shown}` calls itself with the same arguments and recurses forever"),
                )
                .emit();
            }
        }
    }
}

/// The single expression a method body consists of: an expression body, or a block with one
/// `return` or expression statement.
fn only_expression(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if let Some(expr) = decl.child(ARROW_BODY).and_then(tx0_syntax::SyntaxNode::first_child) {
        return Some(expr);
    }
    let block = decl.child(BLOCK)?;
    let statements: Vec<_> = block.children().collect();
    match statements.as_slice() {
        [one] if one.kind() == RETURN_STMT || one.kind() == EXPR_STMT => one.first_child(),
        _ => None,
    }
}
