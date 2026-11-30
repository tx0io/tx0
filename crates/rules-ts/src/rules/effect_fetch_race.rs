use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_EXPR, ARROW_FUNCTION, AWAIT_EXPR, BLOCK, CALL_EXPR, FUNCTION_DECL, FUNCTION_EXPR, NAME_REF,
    RETURN_STMT,
};

use super::{calls, info, react};
use crate::syntax::{arguments, callee, own_descendants, unparen};

/// `useEffect(() => { fetch(`/users/${id}`).then(r => r.json()).then(setUser); }, [id])`:
/// when `id` changes before the first request is answered, two requests are under way, and
/// whichever answers last sets the state, which may be the one for the old `id`. The page
/// then shows data that does not belong to what it displays. A cleanup that sets an
/// `ignore` flag, or aborts the request with an `AbortController`, drops the stale answer.
///
/// Reported are `useEffect` and `useLayoutEffect` calls with a dependency list that is not
/// empty, whose callback calls `fetch` or a method of `axios`, sets state of the same
/// component in a `.then` callback or after an `await`, and has no `return` of its own.
/// Callbacks that mention an `AbortController`, a `signal`, or a flag named `ignore`,
/// `cancelled`, `canceled`, `active`, `mounted` or `isMounted` are left alone.
pub(crate) struct EffectFetchRace(RuleInfo);

impl EffectFetchRace {
    pub(crate) fn new() -> Self {
        Self(info(
            "effect-fetch-race",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an effect fetches data for its dependencies and stores the answer without dropping stale ones",
        ))
    }
}

impl Default for EffectFetchRace {
    fn default() -> Self {
        Self::new()
    }
}

const GUARDS: &[&[u8]] = &[
    b"AbortController",
    b"signal",
    b"ignore",
    b"cancelled",
    b"canceled",
    b"active",
    b"mounted",
    b"isMounted",
];

impl Rule for EffectFetchRace {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).tokens(&["useEffect", "useLayoutEffect"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("fetch") && !cx.text_has("axios") {
            return;
        }
        let states = react::states(cx);
        if states.is_empty() {
            return;
        }
        let mut found = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(react::hook(call).as_deref(), Some("useEffect" | "useLayoutEffect")) {
                continue;
            }
            let args = arguments(call);
            let [callback, deps] = args.as_slice() else { continue };
            let (callback, deps) = (unparen(*callback), unparen(*deps));
            if deps.kind() != ARRAY_EXPR || deps.children().next().is_none() {
                continue;
            }
            if callback.kind() != ARROW_FUNCTION && callback.kind() != FUNCTION_EXPR {
                continue;
            }
            let Some(body) = callback.child(BLOCK) else { continue };
            if own_descendants(body).iter().any(|n| n.kind() == RETURN_STMT)
                || callback.tokens().any(|t| GUARDS.contains(&t.text()))
            {
                continue;
            }
            let Some(owner) = react::enclosing_function(call) else { continue };
            let inside: Vec<SyntaxNode<'_>> = body.descendants().filter(|n| n.kind() == CALL_EXPR).collect();
            if !inside.iter().any(|c| requests(*c)) {
                continue;
            }
            let late_set = inside.iter().copied().find(|c| {
                let Some(target) = callee(*c).filter(|t| t.kind() == NAME_REF) else { return false };
                states.iter().any(|s| s.owner == owner && s.setter.text() == target.text())
                    && after_answer(*c, body)
            });
            let late_set = late_set.or_else(|| {
                // `.then(setUser)` passes the setter itself.
                inside.iter().copied().find(|c| {
                    calls::name(*c) == Some(b"then")
                        && arguments(*c).iter().any(|a| {
                            let a = unparen(*a);
                            a.kind() == NAME_REF
                                && states.iter().any(|s| s.owner == owner && s.setter.text() == a.text())
                        })
                })
            });
            if late_set.is_some() {
                found.push(callee(call).unwrap_or(call));
            }
        }
        for call in found {
            cx.report(call, "this effect stores the answer of a request without dropping answers for old dependencies")
                .note("return a cleanup that sets an `ignore` flag or aborts the request, and check it before setting state")
                .emit();
        }
    }
}

/// Whether a call starts a request: `fetch(...)` or a method of `axios`, or `axios(...)`.
fn requests(call: SyntaxNode<'_>) -> bool {
    let Some(path) = calls::callee(call).and_then(calls::path) else { return false };
    path == [b"fetch".as_slice()] || path.first() == Some(&b"axios".as_slice())
}

/// Whether a call inside an effect runs after an answer: in a function given to `.then`,
/// or after an `await` in an async function of the effect.
fn after_answer(call: SyntaxNode<'_>, body: SyntaxNode<'_>) -> bool {
    for ancestor in call.ancestors().take_while(|a| *a != body) {
        if ![ARROW_FUNCTION, FUNCTION_EXPR, FUNCTION_DECL].contains(&ancestor.kind()) {
            continue;
        }
        let in_then = ancestor
            .parent()
            .and_then(SyntaxNode::parent)
            .is_some_and(|c| c.kind() == CALL_EXPR && calls::name(c) == Some(b"then"));
        let start = call.text_range().start;
        let awaited = ancestor.descendants().any(|n| n.kind() == AWAIT_EXPR && n.text_range().end <= start);
        if in_then || awaited {
            return true;
        }
    }
    false
}
