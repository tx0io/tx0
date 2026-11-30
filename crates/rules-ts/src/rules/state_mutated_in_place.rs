use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxNode, SyntaxToken};
use tx0_ts::kind::{
    ARRAY_EXPR, ARRAY_TYPE, ARROW_FUNCTION, ASSIGN_EXPR, CALL_EXPR, DELETE_KW, FUNCTION_EXPR, INDEX_EXPR,
    MEMBER_EXPR, MINUS2, NAME, NAME_REF, OBJECT_EXPR, OBJECT_TYPE, PARAM, PARAM_LIST, PLUS2, POSTFIX_EXPR,
    PREFIX_EXPR, TUPLE_TYPE, TYPE_ARGS, TYPE_REF,
};

use super::{info, react};
use crate::scope::{Access, Scopes, Target};
use crate::syntax::{arguments, callee, member, unparen};

/// `items.push(item); setItems(items);`: React compares the new state with the old one by
/// identity. Changing the array or object of a state in place leaves it the same object,
/// so React skips the render or shows stale values, and the old state that effects,
/// memoized values and earlier renders still hold changes under them. A new array or
/// object, as `setItems([...items, item])`, is a new state.
///
/// Reported are calls of `push`, `pop`, `shift`, `unshift`, `splice`, `sort`, `reverse`,
/// `fill` and `copyWithin` on the value of a `useState` or `useReducer` pair whose setter
/// the component uses, and assignments, `++`, `--` and `delete` on its members or
/// elements, also further down as in `form.address.city = city`. The parameter of an updater function given to the setter, as in
/// `setItems(prev => { prev.push(item); return prev; })`, is the state too. Only states
/// known to hold plain data count: an array or object literal as the initial value, also
/// returned by an initializer function, or an array, tuple, object literal, `Array` or
/// `Record` type as the type argument. A state that holds an element, a class instance or
/// another object with methods of its own is left alone.
pub(crate) struct StateMutatedInPlace(RuleInfo);

impl StateMutatedInPlace {
    pub(crate) fn new() -> Self {
        Self(info(
            "state-mutated-in-place",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the array or object held by a `useState` state is changed in place, so no render follows",
        ))
    }
}

impl Default for StateMutatedInPlace {
    fn default() -> Self {
        Self::new()
    }
}

const MUTATORS: &[&str] =
    &["push", "pop", "shift", "unshift", "splice", "sort", "reverse", "fill", "copyWithin"];

impl Rule for StateMutatedInPlace {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).tokens(&["useState", "useReducer"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let states = react::states(cx);
        if states.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found: Vec<(SyntaxNode<'_>, String)> = Vec::new();
        for state in &states {
            let Some(value) = state.value else { continue };
            if !holds_plain_data(state.call) {
                continue;
            }
            let Target::Variable(setter) = scopes.resolve(state.setter) else { continue };
            let setter_uses: Vec<SyntaxToken<'_>> =
                scopes.references(setter).filter(|r| r.access == Access::Read).map(|r| r.token).collect();
            if setter_uses.is_empty() {
                continue;
            }
            let name = String::from_utf8_lossy(value.text()).into_owned();
            if let Target::Variable(var) = scopes.resolve(value) {
                for reference in scopes.references(var).filter(|r| r.access == Access::Read) {
                    if let Some(change) = changed_through(reference.token.parent()) {
                        found.push((change, name.clone()));
                    }
                }
            }
            // The parameter of `setItems(prev => ...)` holds the current state.
            for token in &setter_uses {
                let Some(call) = token.parent().parent().filter(|c| c.kind() == CALL_EXPR) else {
                    continue;
                };
                if callee(call).is_none_or(|c| c.first_token() != Some(*token)) {
                    continue;
                }
                let args = arguments(call);
                let [updater] = args.as_slice() else { continue };
                let Some(param) = sole_param(unparen(*updater)) else { continue };
                let Target::Variable(prev) = scopes.resolve(param) else { continue };
                for reference in scopes.references(prev).filter(|r| r.access == Access::Read) {
                    if let Some(change) = changed_through(reference.token.parent()) {
                        found.push((change, String::from_utf8_lossy(param.text()).into_owned()));
                    }
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id().0);
        found.dedup_by_key(|(n, _)| n.id().0);
        for (change, name) in found {
            cx.report(
                change,
                format!("this changes the state `{name}` in place, which React does not notice"),
            )
            .note("make a new array or object with the change and pass that to the setter")
            .emit();
        }
    }
}

/// The expression that changes the object a name refers to, if the name is the object of
/// a mutating method call, of an assignment to a member or element, or of `++`, `--` or
/// `delete` on one.
fn changed_through(name: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if name.kind() != NAME_REF {
        return None;
    }
    // `state.user.name = ...` changes the state as much as `state.name = ...`.
    let mut access = accessed(name)?;
    while let Some(outer) = accessed(access) {
        access = outer;
    }
    let parent = access.parent()?;
    match parent.kind() {
        k if k == CALL_EXPR => {
            let (_, method) = member(access)?;
            (callee(parent) == Some(access) && MUTATORS.contains(&method)).then_some(parent)
        }
        k if k == ASSIGN_EXPR => (parent.first_child() == Some(access)).then_some(parent),
        k if k == POSTFIX_EXPR || k == PREFIX_EXPR => {
            parent.child_tokens().any(|t| [PLUS2, MINUS2, DELETE_KW].contains(&t.kind())).then_some(parent)
        }
        _ => None,
    }
}

/// Whether a `useState` or `useReducer` call says its state is an array or plain object.
fn holds_plain_data(call: SyntaxNode<'_>) -> bool {
    let literal = |n: SyntaxNode<'_>| [ARRAY_EXPR, OBJECT_EXPR].contains(&unparen(n).kind());
    let typed = call.child(TYPE_ARGS).and_then(SyntaxNode::first_child).is_some_and(|t| {
        [ARRAY_TYPE, TUPLE_TYPE, OBJECT_TYPE].contains(&t.kind())
            || (t.kind() == TYPE_REF
                && t.first_token().is_some_and(|n| matches!(n.text(), b"Array" | b"Record")))
    });
    if typed {
        return true;
    }
    let Some(initial) = arguments(call).first().map(|a| unparen(*a)) else { return false };
    if initial.kind() == ARROW_FUNCTION && initial.child(tx0_ts::kind::BLOCK).is_none() {
        return initial.children().last().is_some_and(literal);
    }
    literal(initial)
}

/// The member access or index that a node is the object of.
fn accessed(object: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    object
        .parent()
        .filter(|p| (p.kind() == MEMBER_EXPR || p.kind() == INDEX_EXPR) && p.first_child() == Some(object))
}

/// The declared name of the only parameter of an arrow function or function expression.
fn sole_param(function: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if function.kind() == ARROW_FUNCTION {
        if let Some(name) = function.child(NAME) {
            return Some(name);
        }
    } else if function.kind() != FUNCTION_EXPR {
        return None;
    }
    let params = function.child(PARAM_LIST)?;
    let mut list = params.children().filter(|p| p.kind() == PARAM);
    let (Some(param), None) = (list.next(), list.next()) else { return None };
    param.first_child().filter(|n| n.kind() == NAME)
}
