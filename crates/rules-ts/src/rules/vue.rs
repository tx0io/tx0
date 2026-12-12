//! Vue components written as option objects, as the Vue rules find them.

use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode};
use tx0_ts::kind::{
    CALL_EXPR, EXPORT_ASSIGNMENT, METHOD, NEW_EXPR, OBJECT_EXPR, PROPERTY, SHORTHAND_PROPERTY,
};

use super::calls;
use crate::syntax::{arguments, callee, string_value, unparen};

/// Whether the file uses Vue: it is a single-file component or imports `vue` or a package
/// of it. Worked out once per file for all the Vue rules.
pub(super) fn uses_vue(cx: &Context<'_>) -> bool {
    struct UsesVue(bool);
    cx.shared(|_| {
        let text = cx.text();
        UsesVue(
            crate::sfc::is_component(cx.path())
                || text.contains("'vue'")
                || text.contains("\"vue\"")
                || text.contains("@vue/")
                || text.contains("Vue."),
        )
    })
    .0
}

/// The option objects of the components of a file: the arguments of `defineComponent`,
/// `createApp`, `Vue.extend`, `Vue.component` and `new Vue`, and the object a file that
/// uses Vue exports by default. Found once per file for all the Vue rules.
pub(super) fn components<'a>(cx: &Context<'a>) -> Vec<SyntaxNode<'a>> {
    struct Components(Vec<NodeId>);
    let found = cx.shared(|_| Components(find_components(cx).iter().map(|o| o.id()).collect()));
    let tree = cx.tree();
    found.0.iter().map(|&id| tree.node(id)).collect()
}

fn find_components<'a>(cx: &Context<'a>) -> Vec<SyntaxNode<'a>> {
    if !uses_vue(cx) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for call in cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(NEW_EXPR)) {
        let Some(target) = callee(call) else { continue };
        let options = match target.text() {
            b"defineComponent" | b"createApp" | b"Vue.extend" | b"createSSRApp" => {
                arguments(call).first().copied()
            }
            b"Vue.component" | b"app.component" => arguments(call).get(1).copied(),
            b"Vue" if call.kind() == NEW_EXPR => arguments(call).first().copied(),
            _ => None,
        };
        if let Some(options) = options.map(unparen).filter(|o| o.kind() == OBJECT_EXPR) {
            out.push(options);
        }
    }
    for export in cx.nodes_of(EXPORT_ASSIGNMENT) {
        if let Some(object) = export.children().last().map(unparen).filter(|o| o.kind() == OBJECT_EXPR) {
            out.push(object);
        }
    }
    out.sort_by_key(|o| o.id().0);
    out.dedup();
    out
}

/// The member of an object literal with the given name: a property, a method or a
/// shorthand property.
pub(super) fn member<'a>(object: SyntaxNode<'a>, name: &str) -> Option<SyntaxNode<'a>> {
    object.children().filter(|m| [PROPERTY, METHOD, SHORTHAND_PROPERTY].contains(&m.kind())).find(|m| {
        if m.kind() == SHORTHAND_PROPERTY {
            return m.text() == name.as_bytes();
        }
        calls::property_name(*m).is_some_and(|n| n == name.as_bytes())
    })
}

/// The value of a member: the function of a method, or the value of a property.
pub(super) fn value(member: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    match member.kind() {
        k if k == METHOD => Some(member),
        k if k == PROPERTY => member.children().last().map(unparen),
        _ => None,
    }
}

/// The names of the members of an object literal, with their nodes.
pub(super) fn members(object: SyntaxNode<'_>) -> Vec<(String, SyntaxNode<'_>)> {
    object
        .children()
        .filter(|m| [PROPERTY, METHOD, SHORTHAND_PROPERTY].contains(&m.kind()))
        .filter_map(|m| {
            let name =
                if m.kind() == SHORTHAND_PROPERTY { m.text().to_vec() } else { calls::property_name(m)? };
            Some((String::from_utf8(name).ok()?, m))
        })
        .collect()
}

/// The names of the props a component declares, as an array of strings or the keys of an
/// object.
pub(super) fn prop_names(options: SyntaxNode<'_>) -> Vec<String> {
    let Some(props) = member(options, "props").and_then(value) else { return Vec::new() };
    if props.kind() == tx0_ts::kind::ARRAY_EXPR {
        return props
            .children()
            .filter_map(|e| e.first_token().filter(|t| t.kind() == tx0_ts::kind::STRING))
            .filter_map(|t| string_value(t.text()))
            .collect();
    }
    if props.kind() == OBJECT_EXPR {
        return members(props).into_iter().map(|(n, _)| n).collect();
    }
    Vec::new()
}
