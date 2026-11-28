use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARG_LIST, ARRAY_EXPR, ARRAY_PATTERN, CALL_EXPR, DECLARATOR, EQ, FOR_OF_STMT, HERITAGE_TYPE, INDEX_EXPR,
    LITERAL, MEMBER_EXPR, NEW_EXPR, NON_NULL_EXPR, OBJECT_EXPR, OBJECT_PATTERN, PAREN_EXPR, QUESTION_DOT,
    SPREAD_ELEMENT, TAGGED_TEMPLATE_EXPR, TEMPLATE_EXPR,
};

use super::info;
use crate::syntax::{Constant, constant, one_line, operation, recovered, unparen};

/// `(user?.getName)()`, `[...list?.items]`, `const { id } = data?.user`: an optional chain
/// gives `undefined` when it stops early, and these places throw a `TypeError` on
/// `undefined`. The `?.` promises safety that the code around it takes away.
///
/// The places are: the callee or object of a call, member access, `new` or tagged
/// template when the chain is in parentheses (without them, the chain would continue and
/// stop safely); a spread in an array or arguments; the value destructured by a variable
/// declaration; the iterated value of `for-of`; the right side of `in` and `instanceof`;
/// and the base class of `extends`.
pub(crate) struct UnsafeOptionalChaining(RuleInfo);

impl UnsafeOptionalChaining {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsafe-optional-chaining",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `?.` chain ends where `undefined` throws a `TypeError`",
        ))
    }
}

impl Default for UnsafeOptionalChaining {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsafeOptionalChaining {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.text(&["?."])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Only optional chains are looked at.
        let text = cx.text();
        if !text.contains("?.") {
            return;
        }
        for kind in [MEMBER_EXPR, INDEX_EXPR, CALL_EXPR] {
            for chain in cx.nodes_of(kind) {
                if !is_chain_end(chain) || !optional(chain) {
                    continue;
                }
                let Some(place) = unsafe_place(chain) else { continue };
                if recovered(chain) {
                    continue;
                }
                let shown = one_line(cx, chain);
                cx.report(chain, format!("`{shown}` may be `undefined`, which throws {place}")).emit();
            }
        }
    }
}

/// Whether a member access, element access or call is the outermost link of its chain.
fn is_chain_end(node: SyntaxNode<'_>) -> bool {
    !node.parent().is_some_and(|p| link(p) && p.first_child() == Some(node))
}

fn link(node: SyntaxNode<'_>) -> bool {
    [MEMBER_EXPR, INDEX_EXPR, CALL_EXPR, NON_NULL_EXPR].contains(&node.kind())
}

/// Whether a chain contains `?.`, outside parentheses.
fn optional(chain: SyntaxNode<'_>) -> bool {
    let mut node = Some(chain);
    while let Some(current) = node.filter(|n| link(*n)) {
        if current.child_token(QUESTION_DOT).is_some() && !current.first_child().is_some_and(never_nullish) {
            return true;
        }
        node = current.first_child();
    }
    false
}

/// Whether an expression is a literal or ends in `|| literal` or `?? literal`, so that
/// `?.` after it never stops the chain.
fn never_nullish(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if [ARRAY_EXPR, OBJECT_EXPR, LITERAL, TEMPLATE_EXPR].contains(&expr.kind()) {
        return expr.kind() != LITERAL || constant(expr).is_some_and(|c| c != Constant::Null);
    }
    operation(expr).is_some_and(|op| (op.operator == "||" || op.operator == "??") && never_nullish(op.right))
}

/// Where the value of a chain is used in a way that throws on `undefined`, described for
/// the message.
fn unsafe_place(chain: SyntaxNode<'_>) -> Option<&'static str> {
    let mut node = chain;
    let mut parenthesized = false;
    while let Some(parent) = node.parent().filter(|p| p.kind() == PAREN_EXPR) {
        node = parent;
        parenthesized = true;
    }
    let parent = node.parent()?;
    let kind = parent.kind();
    let first = parent.first_child() == Some(node);
    if parenthesized && first && parent.child_token(QUESTION_DOT).is_none() {
        if kind == CALL_EXPR || kind == TAGGED_TEMPLATE_EXPR {
            return Some("when called");
        }
        if kind == MEMBER_EXPR || kind == INDEX_EXPR {
            return Some("when a member is read");
        }
        if kind == NEW_EXPR {
            return Some("with `new`");
        }
    }
    if kind == SPREAD_ELEMENT {
        let list = parent.parent()?.kind();
        return (list == ARRAY_EXPR || list == ARG_LIST).then_some("when spread");
    }
    if kind == DECLARATOR {
        let pattern =
            parent.first_child().is_some_and(|b| b.kind() == OBJECT_PATTERN || b.kind() == ARRAY_PATTERN);
        let value = parent.child_token(EQ).is_some() && !first;
        return (pattern && value).then_some("when destructured");
    }
    if kind == FOR_OF_STMT && !first {
        return Some("when iterated");
    }
    if kind == HERITAGE_TYPE {
        return Some("as a base class");
    }
    let op = operation(parent)?;
    ((op.operator == "in" || op.operator == "instanceof") && op.right == node)
        .then_some(if op.operator == "in" { "on the right of `in`" } else { "on the right of `instanceof`" })
}
