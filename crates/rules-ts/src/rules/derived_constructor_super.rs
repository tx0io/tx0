use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BLOCK, CALL_EXPR, CLASS_BODY, CONSTRUCTOR, CONSTRUCTOR_KW, EXPR_STMT, EXTENDS_CLAUSE, HERITAGE_TYPE,
    INDEX_EXPR, LITERAL, MEMBER_EXPR, NULL_KW, RETURN_STMT, SUPER_EXPR, THIS_EXPR, THROW_STMT,
};

use super::info;
use crate::syntax::{in_nested_function, recovered, statements, token_span, unparen};

/// The constructor of a class that extends another must call `super(...)` before it uses
/// `this` and before it ends; a class that extends nothing has no parent constructor to
/// call. Each of these mistakes throws when the class is instantiated:
///
/// - a derived constructor without any `super(...)` call, that neither returns nor throws;
/// - `this` or `super.member` used in a statement before the first statement that calls
///   `super(...)` directly in the constructor body;
/// - `super(...)` in a class without `extends`, or one that extends `null`.
///
/// Only calls directly in the constructor body count as the first call, so code that
/// calls `super` in both branches of an `if` is not reported for using `this` after it.
pub(crate) struct DerivedConstructorSuper(RuleInfo);

impl DerivedConstructorSuper {
    pub(crate) fn new() -> Self {
        Self(info(
            "derived-constructor-super",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a constructor uses `this` before `super(...)`, omits it in a derived class or calls it without a parent",
        ))
    }
}

impl Default for DerivedConstructorSuper {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DerivedConstructorSuper {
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
            if recovered(ctor) {
                continue;
            }
            let parent = class
                .child(EXTENDS_CLAUSE)
                .and_then(|e| e.child(HERITAGE_TYPE))
                .and_then(tx0_syntax::SyntaxNode::first_child);
            let calls: Vec<SyntaxNode<'_>> = body
                .descendants()
                .filter(|n| is_super_call(*n) && !in_nested_arrowless_function(*n, body))
                .collect();
            match parent {
                None => {
                    for call in calls {
                        cx.report(call, "`super(...)` is called in a class that extends nothing").emit();
                    }
                }
                Some(base) if is_null(base) => {
                    for call in calls {
                        cx.report(call, "`super(...)` is called in a class that extends `null`").emit();
                    }
                }
                Some(_) => {
                    if calls.is_empty() {
                        let ends = body.descendants().any(|n| {
                            (n.kind() == RETURN_STMT || n.kind() == THROW_STMT)
                                && !in_nested_function(n, body)
                        });
                        if !ends {
                            let message = "this constructor of a derived class never calls `super(...)`";
                            match ctor.child_token(CONSTRUCTOR_KW) {
                                Some(keyword) => {
                                    cx.report_span(token_span(keyword), crate::symbol(ctor), message).emit();
                                }
                                None => cx.report(ctor, message).emit(),
                            }
                        }
                        continue;
                    }
                    for stmt in statements(body) {
                        if stmt.kind() == EXPR_STMT
                            && stmt.first_child().map(unparen).is_some_and(is_super_call)
                        {
                            break;
                        }
                        if stmt.descendants().any(is_super_call) {
                            break;
                        }
                        if let Some(early) =
                            stmt.descendants().find(|n| uses_this(*n) && !in_nested_function(*n, stmt))
                        {
                            cx.report(early, "`this` is used before `super(...)` is called").emit();
                        }
                    }
                }
            }
        }
    }
}

fn is_super_call(node: SyntaxNode<'_>) -> bool {
    node.kind() == CALL_EXPR && node.first_child().is_some_and(|c| c.kind() == SUPER_EXPR)
}

fn uses_this(node: SyntaxNode<'_>) -> bool {
    node.kind() == THIS_EXPR
        || ((node.kind() == MEMBER_EXPR || node.kind() == INDEX_EXPR)
            && node.first_child().is_some_and(|c| c.kind() == SUPER_EXPR))
}

fn is_null(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == NULL_KW)
}

/// Whether a node is inside a function nested in `outer` that has a `this` of its own,
/// unlike an arrow function, which shares the constructor's.
fn in_nested_arrowless_function(node: SyntaxNode<'_>, outer: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .take_while(|a| *a != outer)
        .any(|a| crate::syntax::FUNCTIONS.contains(&a.kind()) && a.kind() != tx0_ts::kind::ARROW_FUNCTION)
}
