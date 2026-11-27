use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    BLOCK, CLASS_DEF, DICT_COMP, DICT_EXPR, FUNCTION_DEF, GENERATOR_EXPR, IDENT, LAMBDA_EXPR, LIST_COMP,
    LIST_EXPR, LITERAL, NONE_KW, RETURN_STMT, SET_COMP, SET_EXPR, STRING_LIT, TUPLE_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{in_nested_scope, unparen};

/// `def __init__(self): ... return True`: Python requires `__init__` to return `None`,
/// and creating an instance fails with a `TypeError` when it returns anything else.
///
/// Only values that are certainly not `None` are reported: literals other than `None`,
/// strings, displays and comprehensions, and lambdas. A value that may be `None`, such as
/// the result of `super().__init__()`, is left alone.
pub(crate) struct ReturnInInit(RuleInfo);

impl ReturnInInit {
    pub(crate) fn new() -> Self {
        Self(RuleInfo {
            version: 2,
            ..info(
                "return-in-init",
                Tier::Default,
                Level::Warning,
                &["bug"],
                "`__init__` hands back a value, and creating the object raises `TypeError`",
            )
        })
    }
}

impl Default for ReturnInInit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnInInit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        for init in tree.root().descendants().filter(|n| is_init(*n)) {
            for stmt in init.descendants().filter(|n| n.kind() == RETURN_STMT) {
                let Some(value) = stmt.first_child().map(unparen) else { continue };
                if in_nested_scope(stmt, init) || !not_none(value) {
                    continue;
                }
                cx.report(
                    value,
                    "`__init__` must return `None`; creating an instance fails with a `TypeError`",
                )
                .emit();
            }
        }
    }
}

/// Whether a node is a method named `__init__` defined in a class body.
fn is_init(node: SyntaxNode<'_>) -> bool {
    node.kind() == FUNCTION_DEF
        && node.child_token(IDENT).is_some_and(|t| t.text() == b"__init__")
        && node
            .parent()
            .is_some_and(|b| b.kind() == BLOCK && b.parent().is_some_and(|c| c.kind() == CLASS_DEF))
}

/// Whether an expression is certainly not `None` by its form.
fn not_none(value: SyntaxNode<'_>) -> bool {
    let kind = value.kind();
    if kind == LITERAL {
        return value.first_token().is_some_and(|t| t.kind() != NONE_KW);
    }
    [
        STRING_LIT,
        TUPLE_EXPR,
        LIST_EXPR,
        SET_EXPR,
        DICT_EXPR,
        LIST_COMP,
        SET_COMP,
        DICT_COMP,
        GENERATOR_EXPR,
        LAMBDA_EXPR,
    ]
    .contains(&kind)
}
