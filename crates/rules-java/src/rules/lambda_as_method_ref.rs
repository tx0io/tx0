use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    BLOCK, CLASS_BODY, EXPR_STMT, LAMBDA_EXPR, NAME, NAME_REF, NEW_EXPR, PARAM, RETURN_STMT,
};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, unparen};

/// `x -> process(x)`, `s -> s.trim()` and `n -> new Box(n)` only forward their parameters.
/// `this::process`, `String::trim` and `Box::new` say which method runs without repeating
/// the parameters.
///
/// Reported is a lambda whose body is one call, or instance creation without a class body,
/// whose arguments are exactly the lambda's parameters in order, either all of them or all
/// but the first when the first is the receiver. A call on another receiver counts only
/// when that receiver is a name, so that the method reference evaluates it the same way.
pub(crate) struct LambdaAsMethodRef(RuleInfo);

impl LambdaAsMethodRef {
    pub(crate) fn new() -> Self {
        Self(info(
            "lambda-as-method-ref",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a lambda only passes its parameters on to one method or constructor, which a method reference names directly",
        ))
    }
}

impl Default for LambdaAsMethodRef {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LambdaAsMethodRef {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for lambda in cx.nodes_of(LAMBDA_EXPR) {
            let params: Vec<&[u8]> = lambda
                .descendants()
                .take_while(|d| d.kind() != BLOCK)
                .filter(|d| {
                    d.kind() == PARAM && d.parent().is_some_and(|p| p == lambda || p.parent() == Some(lambda))
                })
                .filter_map(|p| p.child(NAME).map(tx0_syntax::SyntaxNode::text))
                .collect();
            let Some(body) = lambda.children().last() else { continue };
            let Some(expr) = single_expression(body) else { continue };
            if forwards(expr, &params) {
                found.push(lambda);
            }
        }
        for lambda in found {
            cx.report(
                lambda,
                "this lambda only forwards its parameters; a method reference would name the target",
            )
            .emit();
        }
    }
}

/// The expression a lambda body evaluates, for an expression body or a block of one
/// `return` or expression statement.
fn single_expression(body: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if body.kind() != BLOCK {
        return Some(unparen(body));
    }
    let mut statements = body.children();
    let (Some(only), None) = (statements.next(), statements.next()) else { return None };
    if only.kind() == RETURN_STMT || only.kind() == EXPR_STMT {
        return only.first_child().map(unparen);
    }
    None
}

/// The arguments of a call when they are all simple names.
fn names(args: SyntaxNode<'_>) -> Option<Vec<&[u8]>> {
    args.children().map(|a| (a.kind() == NAME_REF).then(|| a.text())).collect()
}

/// Whether an expression only passes `params` on to a method or constructor.
fn forwards(expr: SyntaxNode<'_>, params: &[&[u8]]) -> bool {
    if expr.kind() == NEW_EXPR {
        if expr.child(CLASS_BODY).is_some()
            || expr.first_child().is_some_and(|c| {
                c.kind() != tx0_java::kind::CLASS_TYPE && c.kind() != tx0_java::kind::TYPE_ARGS
            })
        {
            return false;
        }
        return expr.child(tx0_java::kind::ARG_LIST).and_then(names).is_some_and(|a| a == params);
    }
    let Some(call) = Call::of(expr) else { return false };
    if call.name.kind() == tx0_java::kind::SUPER_KW || call.name.kind() == tx0_java::kind::THIS_KW {
        return false;
    }
    let Some(args) = names(call.args) else { return false };
    match call.receiver.map(unparen) {
        None => !params.is_empty() && args == params,
        Some(receiver) if receiver.kind() == NAME_REF => {
            if params.first() == Some(&receiver.text()) {
                args == params[1..]
            } else {
                !params.is_empty() && args == params && !params.contains(&receiver.text())
            }
        }
        Some(_) => false,
    }
}
