use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::variable_name;

rule! {
    /// A class that declares a method, property or constant twice: PHP stops with a
    /// compile error. Often two versions of a method were kept after a merge. Method names
    /// are compared without regard to case, as PHP does.
    DuplicateMember,
    "duplicate-member",
    Default,
    Error,
    ["bug"],
    "a class declares a member twice",
}

fn check(cx: &mut Context<'_>) {
    let mut found: Vec<(SyntaxNode<'_>, &str, String)> = Vec::new();
    for body in cx.nodes_of(CLASS_BODY) {
        let mut seen: Vec<(&str, String)> = Vec::new();
        for member in body.children() {
            let declared: Vec<(SyntaxNode<'_>, &str, String)> = match member.kind() {
                METHOD_DECL => member
                    .child(NAME)
                    .map(|n| (n, "method", String::from_utf8_lossy(n.text()).to_ascii_lowercase()))
                    .into_iter()
                    .collect(),
                PROPERTY_DECL => member
                    .children()
                    .filter(|c| c.kind() == PROPERTY_ITEM)
                    .filter_map(|i| i.child(VARIABLE))
                    .filter_map(|v| Some((v, "property", variable_name(v)?.to_owned())))
                    .collect(),
                CONST_DECL => member
                    .children()
                    .filter(|c| c.kind() == CONST_ITEM)
                    .filter_map(|i| i.child(NAME))
                    .map(|n| (n, "constant", String::from_utf8_lossy(n.text()).into_owned()))
                    .collect(),
                ENUM_CASE => member
                    .child(NAME)
                    .map(|n| (n, "constant", String::from_utf8_lossy(n.text()).into_owned()))
                    .into_iter()
                    .collect(),
                _ => Vec::new(),
            };
            for (node, what, name) in declared {
                if seen.iter().any(|(w, n)| *w == what && *n == name) {
                    found.push((node, what, name));
                } else {
                    seen.push((what, name));
                }
            }
        }
    }
    for (node, what, name) in found {
        cx.report(node, format!("the {what} `{name}` is declared twice in this class")).emit();
    }
}
