use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ABSTRACT_KW, BINARY_EXPR, CLASS_BODY, CONDITIONAL_EXPR, DOT3, EXPR_STMT, LAMBDA_EXPR, LOCAL_VAR_DECL,
    METHOD_CALL, METHOD_DECL, METHOD_REF, NAME_REF, NEW_EXPR, RETURN_STMT, SWITCH_EXPR, THIS_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl;
use crate::scope::{Scopes, Target};
use crate::syntax::{Call, operation};

/// A method whose body calls the method itself before anything else can happen never
/// returns: each call starts the next, until the stack overflows. This is usually a call
/// that was meant for a field, a delegate or the superclass, as in `size() { return size();
/// }` where `list.size()` or `super.size()` was meant.
///
/// Reported is a call of the method's own name that passes the method's own parameters
/// unchanged and in order, so that it cannot mean another overload, on no receiver, on
/// `this` or on the class's own name for a static method, in one of the statements that
/// open the body and always run: expression statements, declarations and `return`, up to
/// the first statement that may branch. The call must not sit in a branch of a conditional
/// expression, the right side of `&&` or `||`, a lambda or a class body. Methods with
/// variable arity are left alone.
pub(crate) struct UnconditionalSelfCall(RuleInfo);

impl UnconditionalSelfCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "unconditional-self-call",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a method calls itself before anything else runs, so it never returns",
        ))
    }
}

impl Default for UnconditionalSelfCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnconditionalSelfCall {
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
            let Some(body) = decl::body(method) else { continue };
            if decl::has_modifier(method, ABSTRACT_KW) {
                continue;
            }
            let Some(name) = decl::name(method) else { continue };
            // A call of the method writes its name in the body; most bodies do not.
            let range = body.text_range();
            let text = cx.text().get(range.start as usize..range.end as usize).unwrap_or("");
            if !std::str::from_utf8(name).is_ok_and(|name| text.contains(name)) {
                continue;
            }
            let params = decl::parameters(method);
            if params.iter().any(|p| p.child_token(DOT3).is_some()) {
                continue;
            }
            let owner = decl::owner_type(method);
            for stmt in body.children() {
                let kind = stmt.kind();
                if kind != EXPR_STMT && kind != LOCAL_VAR_DECL && kind != RETURN_STMT {
                    break;
                }
                let call = unconditional_calls(stmt).into_iter().find(|call| {
                    let Some(parts) = Call::of(*call) else { return false };
                    parts.name.text() == name
                        && parts.arg_count() == params.len()
                        && parts
                            .arguments()
                            .zip(&params)
                            .all(|(arg, param)| scopes.variable_of(arg).is_some_and(|v| v.node == *param))
                        && parts.receiver.is_none_or(|r| {
                            (r.kind() == THIS_EXPR && r.first_child().is_none())
                                || owner.is_some_and(|o| {
                                    decl::has_modifier(method, tx0_java::kind::STATIC_KW)
                                        && r.kind() == NAME_REF
                                        && decl::name(o) == r.first_token().map(tx0_syntax::SyntaxToken::text)
                                        && scopes.resolve(r) == Target::Unknown
                                })
                        })
                });
                if let Some(call) = call {
                    found.push(call);
                    break;
                }
                if kind == RETURN_STMT {
                    break;
                }
            }
        }
        for call in found {
            cx.report(
                call,
                "this call starts the method over before anything else runs, so it never returns",
            )
            .note("the call was likely meant for a field, a delegate or `super`")
            .emit();
        }
    }
}

/// The method calls in a statement that run whenever the statement runs: not in a branch
/// of `?:`, the right operand of `&&` or `||`, a lambda, a method reference, a switch
/// expression or the body of an anonymous class.
fn unconditional_calls(stmt: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let mut out = Vec::new();
    let mut stack = vec![stmt];
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        if kind == LAMBDA_EXPR || kind == METHOD_REF || kind == CLASS_BODY || kind == SWITCH_EXPR {
            continue;
        }
        if kind == METHOD_CALL {
            out.push(node);
        }
        if kind == CONDITIONAL_EXPR {
            if let Some(condition) = node.first_child() {
                stack.push(condition);
            }
            continue;
        }
        if kind == BINARY_EXPR
            && let Some(op) = operation(node)
            && (op.operator == "&&" || op.operator == "||")
        {
            stack.push(op.left);
            continue;
        }
        if kind == NEW_EXPR {
            stack.extend(node.children().filter(|c| c.kind() != CLASS_BODY));
            continue;
        }
        stack.extend(node.children());
    }
    out
}
