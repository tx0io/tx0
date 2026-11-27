use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, replace};
use tx0_syntax::{SyntaxNode, TriviaClass};
use tx0_ts::kind::{
    ARG_LIST, BLOCK, CALL_EXPR, CLASS_BODY, CONSTRUCTOR, CONSTRUCTOR_KW, DECORATOR, DOT3, EXPR_STMT,
    EXTENDS_CLAUSE, NAME, NAME_REF, PARAM, PARAM_LIST, PRIVATE_KW, PROTECTED_KW, PUBLIC_KW, SPREAD_ELEMENT,
    SUPER_EXPR, TYPE_ANNOTATION,
};

use super::{info, shape};

/// A class gets a constructor without writing one: an empty one for a base class, and one
/// that passes all its arguments to `super` for a derived class. Writing either out adds
/// code that does nothing.
///
/// Reported are a constructor without parameters and with an empty body in a class without
/// `extends`, and a constructor of a derived class whose body only calls `super` with its
/// parameters in the same order, or with `...args` for a rest parameter `...args`. A
/// constructor with an accessibility modifier, a parameter property, a decorator on a
/// parameter or overload signatures changes the class and is left alone, and so is a
/// derived constructor with typed or documented parameters, which narrow or describe what
/// the base constructor accepts. The fix, which
/// removes the constructor, is safe for the empty one; for the derived one it is unsafe,
/// as in TypeScript the parameters can narrow the types the base constructor accepts.
pub(crate) struct UselessConstructor(RuleInfo);

impl UselessConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "useless-constructor",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a constructor does nothing beyond what the default one does",
        ))
    }
}

impl Default for UselessConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UselessConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for constructor in cx.nodes_of(CONSTRUCTOR) {
            let Some(body) = constructor.child(BLOCK) else { continue };
            let Some(params) = constructor.child(PARAM_LIST) else { continue };
            if constructor.child_tokens().any(|t| [PUBLIC_KW, PRIVATE_KW, PROTECTED_KW].contains(&t.kind()))
                || constructor.child(DECORATOR).is_some()
            {
                continue;
            }
            let Some(class_body) = constructor.parent().filter(|p| p.kind() == CLASS_BODY) else { continue };
            let overloaded = class_body.children().filter(|m| m.kind() == CONSTRUCTOR).count() > 1;
            let params: Vec<_> = params.children().filter(|p| p.kind() == PARAM).collect();
            if overloaded || params.iter().any(|p| !plain(*p)) {
                continue;
            }
            let derived = class_body.parent().is_some_and(|c| c.child(EXTENDS_CLAUSE).is_some());
            // Types or documentation on the parameters of a derived constructor narrow or
            // describe what the base accepts, which is a reason to write it.
            if derived
                && (params.iter().any(|p| p.child(TYPE_ANNOTATION).is_some()) || documented(constructor))
            {
                continue;
            }
            let statements: Vec<_> = body.children().collect();
            let useless = if derived {
                statements.len() == 1 && forwards(statements[0], &params)
            } else {
                statements.is_empty() && params.is_empty()
            };
            if !useless {
                continue;
            }
            let applicability = if derived { Applicability::Unsafe } else { Applicability::Safe };
            let message = if derived {
                "this constructor only passes its arguments to `super`, as the default one does"
            } else {
                "this constructor is empty, as the default one is"
            };
            let Some(keyword) = constructor.child_token(CONSTRUCTOR_KW) else { continue };
            cx.report_span(shape::span_of(keyword), crate::symbol(constructor), message)
                .fix(applicability, "remove the constructor", vec![replace(constructor, "")])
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

/// Whether a parameter is a plain name, possibly a rest parameter, without modifiers,
/// decorators, default value or type that would make it more than a pass-through.
fn plain(param: SyntaxNode<'_>) -> bool {
    let name = param.child(NAME);
    name.is_some()
        && param.children().all(|c| c.kind() == NAME || c.kind() == TYPE_ANNOTATION)
        && param.child_tokens().all(|t| t.kind() == DOT3 || t.kind() == tx0_ts::kind::QUESTION)
}

/// Whether a statement is `super(a, b)` with exactly the given parameters in order.
fn forwards(statement: SyntaxNode<'_>, params: &[SyntaxNode<'_>]) -> bool {
    let Some(call) =
        statement.first_child().filter(|c| statement.kind() == EXPR_STMT && c.kind() == CALL_EXPR)
    else {
        return false;
    };
    if call.first_child().is_none_or(|c| c.kind() != SUPER_EXPR) {
        return false;
    }
    let Some(args) = call.child(ARG_LIST) else { return false };
    let args: Vec<_> = args.children().collect();
    args.len() == params.len()
        && args.iter().zip(params).all(|(arg, param)| {
            let rest = param.child_token(DOT3).is_some();
            let (arg, spread) =
                if arg.kind() == SPREAD_ELEMENT { (arg.first_child(), true) } else { (Some(*arg), false) };
            spread == rest
                && arg.is_some_and(|a| {
                    a.kind() == NAME_REF && param.child(NAME).is_some_and(|n| n.text() == a.text())
                })
        })
}
