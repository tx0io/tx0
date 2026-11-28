use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ACCESSOR, ACCESSOR_LIST, ARROW_BODY, ASSIGN_EXPR, EXPLICIT_INTERFACE, IDENT, INITIALIZER_EXPR,
    LAMBDA_EXPR, LOCAL_FUNCTION, MEMBER_ACCESS, NAME_REF, PROPERTY_DECL, RETURN_STMT, THIS_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{body, enclosing_body, intrinsic, name};

/// `public int Count { get { return Count; } }` calls its own getter, which calls it again,
/// until the stack overflows. Usually a backing field such as `count` was meant. Accessors
/// that read the property of another object, as `other.Count`, are left alone.
pub(crate) struct RecursiveProperty(RuleInfo);

impl RecursiveProperty {
    pub(crate) fn new() -> Self {
        Self(info(
            "recursive-property",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a property's accessor reads or assigns the property itself, which recurses until the stack overflows",
        ))
    }
}

impl Default for RecursiveProperty {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RecursiveProperty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if intrinsic(decl) || decl.child(EXPLICIT_INTERFACE).is_some() {
                continue;
            }
            let Some(name) = name(decl).map(<[u8]>::to_vec) else { continue };
            let bodies: Vec<(bool, SyntaxNode<'_>)> =
                match decl.child(ARROW_BODY).and_then(tx0_syntax::SyntaxNode::first_child) {
                    Some(expr) => vec![(true, expr)],
                    None => decl
                        .child(ACCESSOR_LIST)
                        .into_iter()
                        .flat_map(tx0_syntax::SyntaxNode::children)
                        .filter(|a| a.kind() == ACCESSOR)
                        .filter_map(|a| {
                            let getter = a.child_tokens().any(|t| t.text() == b"get");
                            body(a).map(|b| (getter, b))
                        })
                        .collect(),
                };
            for (getter, body) in bodies {
                let found = body.descendants().find(|n| {
                    if !is_self_reference(*n, &name)
                        || enclosing_body(*n)
                            .is_some_and(|b| b.kind() == LAMBDA_EXPR || b.kind() == LOCAL_FUNCTION)
                    {
                        return false;
                    }
                    let assigned = n.parent().is_some_and(|p| {
                        p.kind() == ASSIGN_EXPR
                            && p.first_child().is_some_and(|l| l.id() == n.id())
                            && p.parent().is_none_or(|i| i.kind() != INITIALIZER_EXPR)
                    });
                    if getter { !assigned && direct_value(*n) } else { assigned }
                });
                if let Some(found) = found {
                    let shown = String::from_utf8_lossy(&name).into_owned();
                    let what = if getter { "reads" } else { "assigns" };
                    cx.report(
                        found,
                        format!("the accessor of `{shown}` {what} `{shown}` itself, which recurses forever"),
                    )
                    .emit();
                }
            }
        }
    }
}

/// Whether a node is the simple name `name`, or `this.name`.
fn is_self_reference(node: SyntaxNode<'_>, name: &[u8]) -> bool {
    match node.kind() {
        k if k == NAME_REF => node.text() == name,
        k if k == MEMBER_ACCESS => {
            node.first_child().is_some_and(|r| r.kind() == THIS_EXPR)
                && node.child_tokens().filter(|t| t.kind() == IDENT).last().is_some_and(|t| t.text() == name)
        }
        _ => false,
    }
}

/// Whether the value of a name is what the getter returns unconditionally: the whole
/// returned expression or expression body, not something inside a condition, a `nameof`
/// or a member access on it.
fn direct_value(node: SyntaxNode<'_>) -> bool {
    let Some(parent) = node.parent() else { return false };
    parent.kind() == RETURN_STMT || parent.kind() == ARROW_BODY
}
