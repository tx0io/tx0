use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    AMP, ARG_LIST, BLOCK, CALL_EXPR, COMPOSITE_LIT, EXPR_STMT, FUNC_LIT, GO_STMT, IDENT, NAME, POINTER_TYPE,
    SELECTOR_EXPR, TYPE_NAME, UNARY_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes, Target};
use crate::syntax::unparen;

/// `go func() { wg.Add(1); ... }()`: the counter is raised inside the goroutine it counts,
/// so `wg.Wait` may run first and return before the goroutine has started.
///
/// `wg` must resolve to a variable or parameter declared in the file as a
/// `sync.WaitGroup` or a pointer to one, by its type or by an initializer such as
/// `&sync.WaitGroup{}` or `new(sync.WaitGroup)`, with `sync` resolved through its import.
/// Only an `Add` that is a statement of the goroutine's body itself is reported, and only
/// when the body starts no goroutines of its own, which the `Add` could be counting.
pub(crate) struct WaitGroupAddInGoroutine(RuleInfo);

impl WaitGroupAddInGoroutine {
    pub(crate) fn new() -> Self {
        Self(info(
            "waitgroup-add-in-goroutine",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "`WaitGroup.Add` is called inside the goroutine it counts",
        ))
    }
}

impl Default for WaitGroupAddInGoroutine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WaitGroupAddInGoroutine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[GO_STMT]).imports(&["sync"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"sync") {
            return;
        }
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(GO_STMT) {
            let Some(body) = goroutine_body(stmt) else { continue };
            if body.descendants().any(|n| n.kind() == GO_STMT) {
                continue;
            }
            for call in body.children().filter_map(expression_call) {
                let Some(group) = add_receiver(call) else { continue };
                if is_wait_group(&scopes, group) {
                    let name = cx.text_of(group).to_owned();
                    cx.report(call, format!("`{name}.Add` runs inside the goroutine it counts"))
                        .note(format!(
                            "`{name}.Wait` may return before this goroutine has started; \
                             call `{name}.Add` before the `go` statement"
                        ))
                        .emit();
                }
            }
        }
    }
}

/// The body of the function literal that a `go` statement calls.
fn goroutine_body(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let call = stmt.child(CALL_EXPR)?;
    let function = unparen(call.first_child()?);
    (function.kind() == FUNC_LIT).then(|| function.child(BLOCK)).flatten()
}

/// The call of an expression statement.
fn expression_call(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let call = stmt.first_child().filter(|_| stmt.kind() == EXPR_STMT)?;
    (call.kind() == CALL_EXPR).then_some(call)
}

/// `wg` in `wg.Add(...)`.
fn add_receiver(call: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let selector = call.first_child().filter(|n| n.kind() == SELECTOR_EXPR)?;
    if selector.child_token(IDENT)?.text() != b"Add" {
        return None;
    }
    selector.first_child().filter(|n| n.kind() == NAME)
}

fn is_wait_group(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let Target::Decl(decl) = scopes.resolve(name) else { return false };
    match (decl.ty, decl.value) {
        (Some(ty), _) => is_wait_group_type(scopes, ty),
        (None, Some(value)) => creates_wait_group(scopes, value),
        (None, None) => false,
    }
}

/// `sync.WaitGroup` or `*sync.WaitGroup`, written as a type.
fn is_wait_group_type(scopes: &Scopes<'_>, ty: SyntaxNode<'_>) -> bool {
    let named = if ty.kind() == POINTER_TYPE { ty.first_child() } else { Some(ty) };
    named.is_some_and(|n| n.kind() == TYPE_NAME && scopes.imported(n) == Some((b"sync", b"WaitGroup")))
}

/// `sync.WaitGroup{}`, `&sync.WaitGroup{}` or `new(sync.WaitGroup)`.
fn creates_wait_group(scopes: &Scopes<'_>, value: SyntaxNode<'_>) -> bool {
    let mut value = unparen(value);
    if value.kind() == UNARY_EXPR && value.child_token(AMP).is_some() {
        let Some(operand) = value.first_child() else { return false };
        value = unparen(operand);
    }
    let named = |ty: Option<SyntaxNode<'_>>| {
        ty.is_some_and(|ty| scopes.imported(unparen(ty)) == Some((b"sync", b"WaitGroup")))
    };
    match value.kind() {
        k if k == COMPOSITE_LIT => named(value.first_child()),
        k if k == CALL_EXPR => {
            let callee = value.first_child().map(unparen);
            let builtin_new = callee.is_some_and(|c| scopes.resolve(c) == Target::Builtin("new"));
            let args: Vec<SyntaxNode<'_>> =
                value.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default();
            builtin_new && args.len() == 1 && named(args.first().copied())
        }
        _ => false,
    }
}
