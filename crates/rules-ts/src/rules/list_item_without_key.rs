use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_EXPR, ARROW_FUNCTION, BLOCK, CALL_EXPR, FUNCTION_EXPR, JSX_FRAGMENT, PAREN_EXPR, RETURN_STMT,
};

use super::info;
use crate::jsx::{attribute, has_spread, is_element};
use crate::syntax::{arguments, callee_name, in_nested_function, member, recovered, unparen};

/// `items.map((item) => <li>{item.name}</li>)`: React tells the elements of a list apart by
/// their `key`. Without one, it matches old and new elements by position, so inserting,
/// removing or reordering items mixes up their state, focus and animations, and React
/// warns about it.
///
/// Reported are JSX elements returned from the callback of `map`, `flatMap` or
/// `Array.from`, and JSX elements in an array literal with more than one, that have no
/// `key` attribute and no spread attribute that could set one. A shorthand fragment `<>`
/// in such a place cannot take a key and is reported too. JSX libraries other than React,
/// as Solid, do not use keys, which is why the rule is recommended.
pub(crate) struct ListItemWithoutKey(RuleInfo);

impl ListItemWithoutKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "list-item-without-key",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a JSX element rendered as part of a list has no `key`",
        ))
    }
}

impl Default for ListItemWithoutKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ListItemWithoutKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.text(&["<"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('<') {
            return;
        }
        let mut reported: Vec<SyntaxNode<'_>> = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = callee_name(call) else { continue };
            if !matches!(name, "map" | "flatMap" | "from") {
                continue;
            }
            let args = arguments(call);
            let callback = match name {
                "map" | "flatMap" if call.first_child().and_then(member).is_some() => args.first(),
                "from" => args.get(1),
                _ => continue,
            };
            let Some(callback) = callback.map(|c| unparen(*c)) else { continue };
            if callback.kind() != ARROW_FUNCTION && callback.kind() != FUNCTION_EXPR {
                continue;
            }
            reported.extend(returned_elements(callback));
        }
        for array in cx.nodes_of(ARRAY_EXPR) {
            if array.children().map(unparen).filter(|e| is_element(*e)).nth(1).is_none() {
                continue;
            }
            let elements: Vec<SyntaxNode<'_>> =
                array.children().map(unparen).filter(|e| is_element(*e)).collect();
            if elements.len() > 1 {
                reported.extend(elements);
            }
        }
        for element in reported {
            let keyed = element.kind() != JSX_FRAGMENT
                && (attribute(element, "key").is_some() || has_spread(element));
            if keyed || recovered(element) {
                continue;
            }
            let anchor = crate::jsx::opening(element).unwrap_or(element);
            let message = if element.kind() == JSX_FRAGMENT {
                "a `<>` fragment in a list cannot take a `key`; use `<Fragment key={...}>`"
            } else {
                "this element in a list has no `key`"
            };
            cx.report(anchor, message).emit();
        }
    }
}

/// The JSX elements a callback returns: its expression body, or the values of its
/// `return` statements, through parentheses and conditional operators.
fn returned_elements(callback: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let mut values = Vec::new();
    match callback.child(BLOCK) {
        Some(body) => values.extend(
            body.descendants()
                .filter(|n| n.kind() == RETURN_STMT && !in_nested_function(*n, body))
                .filter_map(tx0_syntax::SyntaxNode::first_child),
        ),
        None => values.extend(callback.children().last()),
    }
    let mut out = Vec::new();
    while let Some(value) = values.pop() {
        let value = unparen(value);
        if is_element(value) {
            out.push(value);
        } else if value.kind() == tx0_ts::kind::CONDITIONAL_EXPR {
            values.extend(value.children().skip(1));
        } else if value.kind() == PAREN_EXPR {
            values.extend(value.first_child());
        }
    }
    out
}
