use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASSIGN_STMT, ATTRIBUTE_EXPR, AUG_ASSIGN_STMT, BINARY_EXPR, CALL_EXPR, CONDITIONAL_EXPR, DICT_COMP,
    EXPR_STMT, FUNCTION_DEF, GENERATOR_EXPR, IDENT, LAMBDA_EXPR, LIST_COMP, NAME, RETURN_STMT, SET_COMP,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::defs::{body, class_of, decorated_with, name};

use super::info;

/// A call of the function to itself among the plain statements that open its body, with no
/// `if`, loop, `try`, `return` or `raise` before it, repeats on every call and ends in
/// `RecursionError`. Property getters that read their own property recurse the same way.
/// Calls inside conditional expressions, `and`/`or`, lambdas and comprehensions may not run
/// and are left alone.
pub(crate) struct UnconditionalRecursion(RuleInfo);

impl UnconditionalRecursion {
    pub(crate) fn new() -> Self {
        Self(info(
            "unconditional-recursion",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a function calls itself before any condition can stop it, so every call recurses until the stack overflows",
        ))
    }
}

impl Default for UnconditionalRecursion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnconditionalRecursion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(own) = name(def) else { continue };
            let method = class_of(def).is_some();
            let property = method && decorated_with(def, &["property", "cached_property"]);
            let shadowed = crate::defs::Params::of(def).is_some_and(|p| {
                p.positional
                    .iter()
                    .chain(&p.keyword_only)
                    .any(|param| param.child_token(IDENT).is_some_and(|t| t.text() == own))
            });
            if shadowed || decorated_with(def, &["overload", "abstractmethod"]) {
                continue;
            }
            for stmt in body(def) {
                if ![EXPR_STMT, ASSIGN_STMT, AUG_ASSIGN_STMT, RETURN_STMT].contains(&stmt.kind()) {
                    break;
                }
                if let Some(call) = recursion(stmt, own, method, property) {
                    cx.report(call, "this call recurses every time, before any condition can stop it").emit();
                    break;
                }
                if stmt.kind() == RETURN_STMT {
                    break;
                }
            }
        }
    }
}

/// The call or read in a statement that runs the function again: `f(...)` for a function,
/// `self.f(...)` for a method, `self.f` for a property.
fn recursion<'a>(stmt: SyntaxNode<'a>, own: &[u8], method: bool, property: bool) -> Option<SyntaxNode<'a>> {
    let maybe = [CONDITIONAL_EXPR, LAMBDA_EXPR, LIST_COMP, SET_COMP, DICT_COMP, GENERATOR_EXPR];
    let mut stack = vec![stmt];
    while let Some(node) = stack.pop() {
        if maybe.contains(&node.kind()) {
            continue;
        }
        if node.kind() == BINARY_EXPR
            && node
                .child_tokens()
                .any(|t| t.kind() == tx0_python::kind::AND_KW || t.kind() == tx0_python::kind::OR_KW)
        {
            continue;
        }
        if node.kind() == CALL_EXPR
            && let Some(callee) = node.first_child()
        {
            let direct = !method && callee.kind() == NAME && callee.text() == own;
            let on_self = method && is_self_attribute(callee, own);
            if direct || on_self {
                return Some(node);
            }
        }
        if property && node.kind() == ATTRIBUTE_EXPR && is_self_attribute(node, own) {
            let called =
                node.parent().is_some_and(|p| p.kind() == CALL_EXPR && p.first_child() == Some(node));
            let written =
                node.parent().is_some_and(|p| p.kind() == ASSIGN_STMT && p.children().last() != Some(node));
            if !called && !written {
                return Some(node);
            }
        }
        stack.extend(node.children());
    }
    None
}

/// Whether an expression is `self.<own>`.
fn is_self_attribute(expr: SyntaxNode<'_>, own: &[u8]) -> bool {
    expr.kind() == ATTRIBUTE_EXPR
        && expr.first_child().is_some_and(|r| r.text() == b"self")
        && expr.child_token(IDENT).is_some_and(|t| t.text() == own)
}
