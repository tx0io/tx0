use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_EXPR, ARROW_FUNCTION, BANG, BLOCK, CALL_EXPR, EXPR_STMT, FUNCTION_EXPR, LITERAL, NAME, NAME_REF,
    NUMBER, OBJECT_EXPR, PARAM, PARAM_LIST, PREFIX_EXPR, SPREAD_ELEMENT,
};

use super::{info, react};
use crate::syntax::{arguments, callee, member, operation, statements, unparen};

/// `useEffect(() => { setCount(count + 1); }, [count])`: the effect runs when `count`
/// changes and changes `count` every time it runs, so it runs again after each render,
/// without end. The same holds for a new array or object made from the state, as with
/// `setItems([...items, item])` or `setItems(items.filter(...))`, which React never sees
/// as equal to the old one.
///
/// Reported are calls of a `useState` or `useReducer` setter that are statements directly
/// in the body of a `useEffect` or `useLayoutEffect` callback, outside any condition, when
/// the dependency list names the state and the new value always differs from it: `!state`,
/// `state + n` or `state - n` with a number other than zero, an array or object literal
/// that spreads the state next to other entries, or a call of `concat`, `map`, `filter`,
/// `slice`, `flat`, `flatMap`, `toSorted`, `toReversed`, `toSpliced` or `with` on it, also
/// as the body of an updater function `prev => ...`.
pub(crate) struct EffectUpdatesOwnDependency(RuleInfo);

impl EffectUpdatesOwnDependency {
    pub(crate) fn new() -> Self {
        Self(info(
            "effect-updates-own-dependency",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an effect always changes a state that is in its own dependency list, so it runs without end",
        ))
    }
}

impl Default for EffectUpdatesOwnDependency {
    fn default() -> Self {
        Self::new()
    }
}

const COPYING_METHODS: &[&str] =
    &["concat", "map", "filter", "slice", "flat", "flatMap", "toSorted", "toReversed", "toSpliced", "with"];

impl Rule for EffectUpdatesOwnDependency {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).tokens(&["useEffect", "useLayoutEffect"])
    }

    fn check(&self, cx: &mut Context<'_>) {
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
            if deps.kind() != ARRAY_EXPR
                || (callback.kind() != ARROW_FUNCTION && callback.kind() != FUNCTION_EXPR)
            {
                continue;
            }
            let Some(owner) = react::enclosing_function(call) else { continue };
            let listed: Vec<&[u8]> =
                deps.children().filter(|d| d.kind() == NAME_REF).map(SyntaxNode::text).collect();
            let updates: Vec<SyntaxNode<'_>> = match callback.child(BLOCK) {
                Some(body) => statements(body)
                    .filter(|s| s.kind() == EXPR_STMT)
                    .filter_map(|s| s.first_child().map(unparen))
                    .collect(),
                None => callback.children().last().map(unparen).into_iter().collect(),
            };
            for update in updates.into_iter().filter(|u| u.kind() == CALL_EXPR) {
                let Some(target) = callee(update).filter(|c| c.kind() == NAME_REF) else { continue };
                let Some(state) =
                    states.iter().find(|s| s.owner == owner && s.setter.text() == target.text())
                else {
                    continue;
                };
                let Some(value) = state.value else { continue };
                if !listed.contains(&value.text()) {
                    continue;
                }
                let update_args = arguments(update);
                let [new_value] = update_args.as_slice() else { continue };
                if always_differs(*new_value, value.text()) {
                    found.push((update, String::from_utf8_lossy(value.text()).into_owned()));
                }
            }
        }
        for (update, name) in found {
            cx.report(
                update,
                format!("this effect depends on `{name}` and changes it on every run, so it never stops"),
            )
            .note("compute the value during render, or set it only under a condition that becomes false")
            .emit();
        }
    }
}

/// Whether a new value made from the state `name` is never the same as the state.
fn always_differs(expr: SyntaxNode<'_>, name: &[u8]) -> bool {
    let expr = unparen(expr);
    let is_state = |n: SyntaxNode<'_>| {
        let n = unparen(n);
        n.kind() == NAME_REF && n.text() == name
    };
    match expr.kind() {
        k if k == PREFIX_EXPR => {
            expr.first_token().is_some_and(|t| t.kind() == BANG) && expr.first_child().is_some_and(is_state)
        }
        k if k == ARRAY_EXPR || k == OBJECT_EXPR => {
            let entries: Vec<SyntaxNode<'_>> = expr.children().collect();
            entries.len() > 1
                && entries.iter().any(|e| e.kind() == SPREAD_ELEMENT && e.first_child().is_some_and(is_state))
        }
        k if k == CALL_EXPR => callee(expr)
            .and_then(member)
            .is_some_and(|(object, method)| is_state(object) && COPYING_METHODS.contains(&method)),
        k if k == ARROW_FUNCTION => {
            let Some(param) = sole_param(expr) else { return false };
            expr.child(BLOCK).is_none()
                && expr.children().last().is_some_and(|body| always_differs(body, param.text()))
        }
        _ => operation(expr).is_some_and(|op| {
            matches!(op.operator, "+" | "-")
                && ((is_state(op.left) && nonzero_number(op.right))
                    || (op.operator == "+" && is_state(op.right) && nonzero_number(op.left)))
        }),
    }
}

/// The name of the only parameter of an arrow function, without a default or pattern.
fn sole_param(arrow: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if let Some(name) = arrow.child(NAME) {
        return Some(name);
    }
    let params = arrow.child(PARAM_LIST)?;
    let mut list = params.children().filter(|p| p.kind() == PARAM);
    let (Some(param), None) = (list.next(), list.next()) else { return None };
    let name = param.first_child().filter(|n| n.kind() == NAME)?;
    (param.children().count() == 1
        || param.children().nth(1).is_some_and(|t| t.kind() == tx0_ts::kind::TYPE_ANNOTATION))
    .then_some(name)
}

/// Whether an expression is a number literal other than zero.
fn nonzero_number(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL
        && expr.first_token().is_some_and(|t| {
            t.kind() == NUMBER && crate::syntax::number_value(t.text()).is_some_and(|v| v != 0.0)
        })
}
