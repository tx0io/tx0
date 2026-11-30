use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `lifecycleScope` of an activity or fragment is cancelled only when it is destroyed. A
/// flow collected in a coroutine launched there keeps running while the screen is in the
/// background, doing work nobody sees, and in a fragment it touches views after
/// `onDestroyView` has dropped them. `repeatOnLifecycle` or `flowWithLifecycle` stop the
/// collection when the screen stops and start it again when it returns.
///
/// Reported for `collect`, `collectLatest` and `collectIndexed` in the lambda of
/// `lifecycleScope.launch` (through lambdas that run in place) in a class that extends an
/// activity or a fragment, and for `launchIn(lifecycleScope)`, when neither
/// `repeatOnLifecycle` nor `flowWithLifecycle` is in the way. Files that import nothing
/// from `androidx.lifecycle` are left alone.
pub(crate) struct FlowWithoutLifecycle(RuleInfo);

impl FlowWithoutLifecycle {
    pub(crate) fn new() -> Self {
        Self(info(
            "flow-collected-without-lifecycle",
            Tier::Strict,
            Level::Warning,
            &["bug", "android", "async"],
            "a flow is collected in `lifecycleScope` without `repeatOnLifecycle`, so it keeps running while the screen is stopped",
        ))
    }
}

impl Default for FlowWithoutLifecycle {
    fn default() -> Self {
        Self::new()
    }
}

const COLLECTORS: &[&str] = &["collect", "collectLatest", "collectIndexed"];
const GUARDS: &[&str] = &["repeatOnLifecycle", "flowWithLifecycle", "launchWhenStarted", "launchWhenResumed"];

impl Rule for FlowWithoutLifecycle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("lifecycleScope") || !Imports::of(cx).uses_package("androidx.lifecycle") {
            return;
        }
        for call in calls_named(cx, &["launch", "launchIn"]) {
            if !in_screen(call.node) {
                continue;
            }
            if call.name() == Some("launchIn") {
                let scoped = call.arg(0, "scope").is_some_and(is_lifecycle_scope);
                let guarded = call.receiver().is_some_and(|r| {
                    std::iter::once(r)
                        .chain(r.descendants())
                        .any(|n| Call::of(n).and_then(Call::name).is_some_and(|name| GUARDS.contains(&name)))
                });
                if scoped && !guarded {
                    cx.report(
                        call.node,
                        "`launchIn(lifecycleScope)` keeps collecting while the screen is stopped",
                    )
                    .note("add `flowWithLifecycle(lifecycle)` before `launchIn`")
                    .emit();
                }
                continue;
            }
            if !call.receiver().is_some_and(is_lifecycle_scope) {
                continue;
            }
            let [lambda] = call.lambdas()[..] else { continue };
            if lambda
                .descendants()
                .any(|n| Call::of(n).and_then(Call::name).is_some_and(|name| GUARDS.contains(&name)))
            {
                continue;
            }
            let collect = lambda.descendants().find(|n| {
                Call::of(*n).is_some_and(|c| {
                    c.name().is_some_and(|name| COLLECTORS.contains(&name))
                        && c.receiver().is_some()
                        && runs_in(*n, lambda)
                })
            });
            let Some(collect) = collect else { continue };
            let at = Call::of(collect).map_or(collect, |c| c.callee);
            cx.report(
                at,
                "the flow is collected in `lifecycleScope` and keeps running while the screen is stopped",
            )
            .note("collect inside `repeatOnLifecycle(Lifecycle.State.STARTED)`")
            .emit();
        }
    }
}

/// Whether an expression is `lifecycleScope`, `viewLifecycleOwner.lifecycleScope` or
/// `lifecycle.coroutineScope`.
fn is_lifecycle_scope(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    names(expr, "lifecycleScope") || names(expr, "lifecycle.coroutineScope")
}

/// Whether a node is in a class that extends an activity or a fragment.
fn in_screen(node: SyntaxNode<'_>) -> bool {
    node.ancestors().filter(|a| a.kind() == CLASS_DECL).any(|class| {
        class.child(SUPERTYPE_LIST).is_some_and(|list| {
            list.children()
                .filter_map(|s| s.descendants().find(|d| d.kind() == USER_TYPE))
                .any(|t| type_name(t).is_some_and(|n| n.ends_with("Activity") || n.ends_with("Fragment")))
        })
    })
}

/// Whether a node runs as part of a lambda: every lambda between them is passed to a call
/// that runs it in place, or to `launch` or `async`, whose coroutines are children in the
/// same scope.
fn runs_in(node: SyntaxNode<'_>, lambda: SyntaxNode<'_>) -> bool {
    for ancestor in node.ancestors() {
        if ancestor.id() == lambda.id() {
            return true;
        }
        match ancestor.kind() {
            LAMBDA_EXPR => {
                let inline = call_of_lambda(ancestor)
                    .and_then(Call::name)
                    .is_some_and(|n| INLINE_SCOPES.contains(&n) || matches!(n, "launch" | "async"));
                if !inline {
                    return false;
                }
            }
            FUN_DECL | ANON_FUN | CLASS_BODY | OBJECT_LITERAL => return false,
            _ => {}
        }
    }
    false
}
