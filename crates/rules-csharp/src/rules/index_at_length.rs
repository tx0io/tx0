use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ASSIGN_EXPR, BINARY_EXPR, BRACKETED_ARG_LIST, ELEMENT_ACCESS, FOR_STMT, IDENT, MEMBER_ACCESS, MINUS2,
    NAME_REF, PLUS2, POSTFIX_EXPR, PREFIX_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{one_line, operation, plain_path, same_tokens, unparen};

/// `items[items.Length]` and `list[list.Count]` are always out of range: the last element is at
/// `Length - 1`. A `for` loop whose condition is `i <= items.Length` and that indexes
/// `items[i]` hits the same index in its last round.
pub(crate) struct IndexAtLength(RuleInfo);

impl IndexAtLength {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-at-length",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an array or list is indexed with its own length, one past its last element",
        ))
    }
}

impl Default for IndexAtLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexAtLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for access in cx.nodes_of(ELEMENT_ACCESS) {
            let Some(target) = access.first_child() else { continue };
            let Some(args) = access.child(BRACKETED_ARG_LIST) else { continue };
            let index: Vec<_> = args.children().filter_map(tx0_syntax::SyntaxNode::first_child).collect();
            let [index] = index.as_slice() else { continue };
            if is_size_of(*index, target) {
                let shown = one_line(cx, access);
                cx.report(access, format!("`{shown}` is one past the last element")).emit();
            }
        }
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(cond) = stmt.children().find(|c| c.kind() == BINARY_EXPR) else { continue };
            let Some(op) = operation(cond) else { continue };
            if op.operator != "<=" || op.left.kind() != NAME_REF {
                continue;
            }
            let Some(body) = stmt.children().last() else { continue };
            let hit = body.descendants().filter(|n| n.kind() == ELEMENT_ACCESS).find(|access| {
                let Some(target) = access.first_child() else { return false };
                let index: Vec<_> = access
                    .child(BRACKETED_ARG_LIST)
                    .into_iter()
                    .flat_map(tx0_syntax::SyntaxNode::children)
                    .filter_map(tx0_syntax::SyntaxNode::first_child)
                    .collect();
                matches!(index.as_slice(), [i] if same_tokens(*i, op.left)) && is_size_of(op.right, target)
            });
            if let Some(access) = hit {
                if writes_counter(body, op.left) || guarded(body, op.left, op.right) {
                    continue;
                }
                let shown = one_line(cx, cond);
                cx.report(cond, format!("with `{shown}` the last round indexes one past the end"))
                    .label(access, "indexed here")
                    .emit();
            }
        }
    }
}

/// Whether `size` is `target.Length`, `target.Count` or `target.Count()`.
fn is_size_of(size: SyntaxNode<'_>, target: SyntaxNode<'_>) -> bool {
    let size = unparen(size);
    if size.kind() != MEMBER_ACCESS || !plain_path(target) {
        return false;
    }
    let Some(receiver) = size.first_child() else { return false };
    let last = size.child_tokens().filter(|t| t.kind() == IDENT).last();
    last.is_some_and(|t| t.text() == b"Length" || t.text() == b"Count") && same_tokens(receiver, target)
}

/// Whether a loop body assigns or increments its counter.
fn writes_counter(body: SyntaxNode<'_>, counter: SyntaxNode<'_>) -> bool {
    body.descendants().any(|n| {
        (n.kind() == ASSIGN_EXPR && n.first_child().is_some_and(|l| same_tokens(l, counter)))
            || ((n.kind() == PREFIX_EXPR || n.kind() == POSTFIX_EXPR)
                && n.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
                && n.first_child().is_some_and(|o| same_tokens(o, counter)))
    })
}

/// Whether a loop body compares the counter with the size, which guards the last round.
fn guarded(body: SyntaxNode<'_>, counter: SyntaxNode<'_>, size: SyntaxNode<'_>) -> bool {
    body.descendants().filter_map(operation).any(|o| {
        matches!(o.operator, "<" | "==" | "!=" | ">=" | ">" | "<=")
            && (same_tokens(o.left, counter) && same_tokens(o.right, size)
                || same_tokens(o.right, counter) && same_tokens(o.left, size))
    })
}
