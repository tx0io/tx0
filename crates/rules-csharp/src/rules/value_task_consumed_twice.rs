use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    AWAIT_EXPR, BLOCK, DO_STMT, FOR_STMT, FOREACH_STMT, LAMBDA_EXPR, LOCAL_DECL, LOCAL_FUNCTION,
    MEMBER_ACCESS, NAME, NAME_REF, VAR_DECLARATOR, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{text_has, unparen, writes};
use crate::types::{type_child, type_text};

/// ```csharp
/// ValueTask<int> read = stream.ReadAsync(buffer);
/// int count = await read;
/// log.Debug("read {0}", await read); // the second await is undefined
/// ```
///
/// A `ValueTask` may wrap a pooled object that is reused as soon as its result has been
/// taken once. Awaiting it a second time, or awaiting it in a loop, may return the result
/// of an unrelated operation, throw or hang; the documentation of `ValueTask` allows one
/// await only. `AsTask()` makes a `Task` that can be awaited many times.
///
/// Reported is a local variable declared as `ValueTask` or `ValueTask<T>` that is awaited,
/// or read through `Result`, `AsTask()` or `GetAwaiter()`, twice in the same list of
/// statements, or once inside a loop it was declared outside of without being assigned
/// in the loop.
pub(crate) struct ValueTaskConsumedTwice(RuleInfo);

impl ValueTaskConsumedTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "value-task-consumed-twice",
            Tier::Strict,
            Level::Error,
            &["bug", "async"],
            "a `ValueTask` is awaited or read more than once, which its contract forbids",
        ))
    }
}

impl Default for ValueTaskConsumedTwice {
    fn default() -> Self {
        Self::new()
    }
}

const LOOPS: [tx0_syntax::SyntaxKind; 4] = [FOR_STMT, FOREACH_STMT, WHILE_STMT, DO_STMT];

impl Rule for ValueTaskConsumedTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["ValueTask"]) {
            return;
        }
        let mut found: Vec<(SyntaxNode<'_>, &'static str)> = Vec::new();
        for decl in cx.nodes_of(LOCAL_DECL) {
            let Some(ty) = type_child(decl).map(type_text) else { continue };
            let base = ty.split('<').next().unwrap_or(&ty);
            if base != "ValueTask" && base != "System.Threading.Tasks.ValueTask" {
                continue;
            }
            let Some(scope) = decl.parent() else { continue };
            for declarator in decl.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                let Some(name) = declarator.child(NAME).map(|n| n.text().to_vec()) else { continue };
                let uses: Vec<SyntaxNode<'_>> = scope
                    .descendants()
                    .filter(|n| {
                        n.kind() == NAME_REF && n.text() == name.as_slice() && n.children().next().is_none()
                    })
                    .filter(|n| n.text_range().start > declarator.text_range().end)
                    .collect();
                // A variable that is assigned again holds another operation each time.
                if writes(scope, &name) || uses.iter().any(|u| in_closure(*u, scope)) {
                    continue;
                }
                let consumed: Vec<SyntaxNode<'_>> = uses.iter().copied().filter(|u| consumes(*u)).collect();
                if let Some(second) = consumed.get(1).filter(|s| straight_line(consumed[0], **s, scope)) {
                    found.push((*second, "this `ValueTask` is consumed a second time"));
                    continue;
                }
                if let Some(looped) = consumed.iter().find(|u| loop_between(**u, scope)) {
                    found.push((*looped, "this `ValueTask` is consumed on every pass of the loop"));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message)
                .note("a `ValueTask` may be awaited only once; call `AsTask()` once to await it again")
                .emit();
        }
    }
}

/// Whether a use takes the result: `await x`, `x.Result`, `x.AsTask()`, `x.GetAwaiter()`.
fn consumes(name: SyntaxNode<'_>) -> bool {
    let Some(parent) = name.parent() else { return false };
    if parent.kind() == AWAIT_EXPR {
        return true;
    }
    if parent.kind() == tx0_csharp::kind::PAREN_EXPR {
        return parent.parent().is_some_and(|p| p.kind() == AWAIT_EXPR && unparen(parent) == name);
    }
    parent.kind() == MEMBER_ACCESS
        && parent.first_child() == Some(name)
        && parent
            .last_token()
            .is_some_and(|t| matches!(t.text(), b"Result" | b"AsTask" | b"GetAwaiter" | b"ConfigureAwait"))
}

/// Whether a use sits in a lambda or local function within the scope.
fn in_closure(node: SyntaxNode<'_>, scope: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .take_while(|a| *a != scope)
        .any(|a| a.kind() == LAMBDA_EXPR || a.kind() == LOCAL_FUNCTION)
}

/// Whether two uses run one after the other: each is in a statement of the same block,
/// reached from there without passing a branch or a loop.
fn straight_line<'a>(first: SyntaxNode<'a>, second: SyntaxNode<'a>, scope: SyntaxNode<'a>) -> bool {
    let block_of = |n: SyntaxNode<'a>| -> Option<SyntaxNode<'a>> {
        let mut child = n;
        for a in n.ancestors() {
            if a.kind() == BLOCK {
                return Some(a);
            }
            // Only expressions and plain statements between the use and its block.
            let k = a.kind();
            if LOOPS.contains(&k)
                || k == tx0_csharp::kind::IF_STMT
                || k == tx0_csharp::kind::SWITCH_STMT
                || k == tx0_csharp::kind::CONDITIONAL_EXPR
                || k == tx0_csharp::kind::TRY_STMT
                || (k == tx0_csharp::kind::BINARY_EXPR
                    && a.first_child() != Some(child)
                    && crate::syntax::operation(a).is_some_and(|o| matches!(o.operator, "&&" | "||" | "??")))
            {
                return None;
            }
            child = a;
        }
        None
    };
    let (Some(a), Some(b)) = (block_of(first), block_of(second)) else { return false };
    a == b && (a == scope || scope.kind() == BLOCK)
}

/// Whether a loop lies between a use and the scope that declares the variable.
fn loop_between(node: SyntaxNode<'_>, scope: SyntaxNode<'_>) -> bool {
    node.ancestors().take_while(|a| *a != scope).any(|a| LOOPS.contains(&a.kind()))
}
