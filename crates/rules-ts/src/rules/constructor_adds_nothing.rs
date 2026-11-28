use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::{SyntaxNode, TriviaClass};
use tx0_ts::kind::{
    ARG_LIST, BLOCK, CALL_EXPR, CLASS_BODY, CONSTRUCTOR, DECORATOR, DOT3, EXPR_STMT, EXTENDS_CLAUSE, NAME,
    NAME_REF, OVERRIDE_KW, PARAM, PARAM_LIST, PRIVATE_KW, PROTECTED_KW, PUBLIC_KW, READONLY_KW,
    SPREAD_ELEMENT, SUPER_EXPR, TYPE_ANNOTATION,
};

use super::info;
use crate::syntax::{recovered, statements, unparen};

/// `constructor() {}` without parameters in a class without a parent, or `constructor(a, b) { super(a, b); }`
/// in one with: a constructor that does exactly what the implicit one would can go.
///
/// Constructors with modifiers such as `private` or `protected`, which change who may
/// create instances, with decorators, with parameter properties or with overload
/// signatures are left alone; so are those in a class with a parent whose parameters have
/// type annotations, which may narrow the parent's signature, or that carry a
/// documentation comment, which describes what the parent accepts. The fix removes the
/// constructor. It is safe in a class without a parent; in one with a parent it is not,
/// because the implicit constructor passes on every argument, not only the declared ones.
pub(crate) struct ConstructorAddsNothing(RuleInfo);

impl ConstructorAddsNothing {
    pub(crate) fn new() -> Self {
        Self(info(
            "constructor-adds-nothing",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a constructor does only what the implicit one would",
        ))
    }
}

impl Default for ConstructorAddsNothing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstructorAddsNothing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONSTRUCTOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for ctor in cx.nodes_of(CONSTRUCTOR) {
            let Some(body) = ctor.child(BLOCK) else { continue };
            let Some(class) =
                ctor.parent().filter(|b| b.kind() == CLASS_BODY).and_then(tx0_syntax::SyntaxNode::parent)
            else {
                continue;
            };
            // Modifiers and decorators come before the `constructor` keyword.
            let plain = ctor.first_token().is_some_and(|t| t.kind() == tx0_ts::kind::CONSTRUCTOR_KW)
                && ctor.child(DECORATOR).is_none();
            let Some(params) = ctor.child(PARAM_LIST) else { continue };
            let derived = class.child(EXTENDS_CLAUSE).is_some();
            let overloaded =
                ctor.parent().is_some_and(|b| b.children().filter(|m| m.kind() == CONSTRUCTOR).count() > 1);
            if !plain || overloaded || recovered(ctor) || (derived && documented(ctor)) {
                continue;
            }
            let property = params.children().any(|p| {
                p.kind() == PARAM
                    && p.first_token().is_some_and(|t| {
                        [PUBLIC_KW, PRIVATE_KW, PROTECTED_KW, READONLY_KW, OVERRIDE_KW].contains(&t.kind())
                    })
            });
            let redundant = !property
                && if derived {
                    forwards(params, body)
                } else {
                    statements(body).next().is_none() && params.children().next().is_none()
                };
            if !redundant {
                continue;
            }
            let applicability = if derived { Applicability::Unsafe } else { Applicability::Safe };
            cx.report(params, "this constructor does nothing the implicit one would not")
                .fix(applicability, "remove the constructor", vec![replace(ctor, "")])
                .emit();
        }
    }
}

/// Whether a documentation comment, `/** ... */`, comes right before a node.
fn documented(node: SyntaxNode<'_>) -> bool {
    node.first_token().is_some_and(|t| {
        t.leading_trivia().any(|p| p.class() == TriviaClass::Comment && p.text().starts_with(b"/**"))
    })
}

/// Whether a body only calls `super` with the parameters, in order, as plain names or a
/// rest parameter spread.
fn forwards(params: SyntaxNode<'_>, body: SyntaxNode<'_>) -> bool {
    let mut list = statements(body);
    let (Some(stmt), None) = (list.next(), list.next()) else { return false };
    let Some(call) =
        stmt.first_child().map(unparen).filter(|c| stmt.kind() == EXPR_STMT && c.kind() == CALL_EXPR)
    else {
        return false;
    };
    if call.first_child().is_none_or(|c| c.kind() != SUPER_EXPR) {
        return false;
    }
    let args: Vec<SyntaxNode<'_>> = call.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default();
    let params: Vec<SyntaxNode<'_>> = params.children().filter(|p| p.kind() == PARAM).collect();
    params.len() == args.len()
        && params.iter().zip(&args).all(|(param, arg)| {
            let simple = param.children().count() == 1 && param.child(TYPE_ANNOTATION).is_none();
            let Some(name) = param.child(NAME).filter(|_| simple) else { return false };
            let rest = param.child_token(DOT3).is_some();
            let arg = if rest {
                if arg.kind() == SPREAD_ELEMENT { arg.first_child() } else { None }
            } else {
                Some(*arg)
            };
            arg.is_some_and(|a| a.kind() == NAME_REF && a.text() == name.text())
        })
}
