//! Questions about JSX elements that several rules ask.

use tx0_syntax::{SyntaxNode, SyntaxToken};
use tx0_ts::kind::{
    JSX_ATTRIBUTE, JSX_ELEMENT, JSX_EXPRESSION, JSX_FRAGMENT, JSX_OPENING_ELEMENT, JSX_SELF_CLOSING_ELEMENT,
    JSX_SPREAD_ATTRIBUTE, STRING,
};

use crate::syntax::token_str;

/// Whether a node is a JSX element, with or without children, or a fragment.
pub(crate) fn is_element(node: SyntaxNode<'_>) -> bool {
    [JSX_ELEMENT, JSX_SELF_CLOSING_ELEMENT, JSX_FRAGMENT].contains(&node.kind())
}

/// The node that holds the tag name and attributes of an element: its opening tag, or the
/// element itself when it closes itself.
pub(crate) fn opening(element: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    match element.kind() {
        k if k == JSX_SELF_CLOSING_ELEMENT => Some(element),
        k if k == JSX_ELEMENT => element.child(JSX_OPENING_ELEMENT),
        _ => None,
    }
}

/// The attributes of an element, spreads included, in order.
pub(crate) fn attributes(element: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    opening(element)
        .map(|o| {
            o.children().filter(|c| c.kind() == JSX_ATTRIBUTE || c.kind() == JSX_SPREAD_ATTRIBUTE).collect()
        })
        .unwrap_or_default()
}

/// The name of an attribute as written, as `className` or `xlink:href`.
pub(crate) fn attribute_name(attribute: SyntaxNode<'_>) -> Option<String> {
    if attribute.kind() != JSX_ATTRIBUTE {
        return None;
    }
    match attribute.first_child() {
        Some(name) if name.kind() == tx0_ts::kind::JSX_NAMESPACED_NAME => {
            Some(String::from_utf8_lossy(name.text()).into_owned())
        }
        _ => attribute.first_token().map(|t| token_str(t).to_owned()),
    }
}

/// The attribute of an element with the given name.
pub(crate) fn attribute<'a>(element: SyntaxNode<'a>, name: &str) -> Option<SyntaxNode<'a>> {
    attributes(element).into_iter().find(|a| attribute_name(*a).as_deref() == Some(name))
}

/// Whether an element has a spread attribute, which may set any attribute.
pub(crate) fn has_spread(element: SyntaxNode<'_>) -> bool {
    attributes(element).iter().any(|a| a.kind() == JSX_SPREAD_ATTRIBUTE)
}

/// The string value of an attribute written as `name="value"`, without quotes.
pub(crate) fn string_value(attribute: SyntaxNode<'_>) -> Option<String> {
    let token: SyntaxToken<'_> = attribute.child_tokens().find(|t| t.kind() == STRING)?;
    let text = token_str(token);
    Some(text.get(1..text.len().checked_sub(1)?)?.to_owned())
}

/// The expression of an attribute written as `name={expression}`.
pub(crate) fn expression_value(attribute: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    attribute.child(JSX_EXPRESSION).and_then(SyntaxNode::first_child)
}

/// The tag name of an element as written, as `div`, `Button` or `ui.Button`.
pub(crate) fn tag_name(element: SyntaxNode<'_>) -> Option<String> {
    let open = opening(element)?;
    let name = match open.elements().nth(1)? {
        tx0_syntax::Element::Token(t)
            if t.kind() == tx0_ts::kind::IDENT || tx0_ts::kind::KEYWORDS.contains(t.kind()) =>
        {
            token_str(t).to_owned()
        }
        tx0_syntax::Element::Node(n) => String::from_utf8_lossy(n.text()).into_owned(),
        tx0_syntax::Element::Token(_) => return None,
    };
    (!name.is_empty()).then_some(name)
}

/// The children of an element between its tags.
pub(crate) fn children(element: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    if element.kind() != JSX_ELEMENT && element.kind() != JSX_FRAGMENT {
        return Vec::new();
    }
    let all: Vec<SyntaxNode<'_>> = element.children().collect();
    all.get(1..all.len().saturating_sub(1)).map(<[_]>::to_vec).unwrap_or_default()
}

/// The text tokens between the tags of an element.
pub(crate) fn text_tokens(element: SyntaxNode<'_>) -> Vec<SyntaxToken<'_>> {
    element.child_tokens().filter(|t| t.kind() == tx0_ts::kind::JSX_TEXT).collect()
}
