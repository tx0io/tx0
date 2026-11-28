use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, CALL_EXPR, DECLARATOR, EXPR_STMT, MEMBER_EXPR, NAME, NEW_EXPR};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{arguments, callee, member, unparen};

/// A local collection that only receives elements through `push`, `add` or `set` and is
/// never read, iterated, returned or passed on does nothing but cost memory. The code that
/// was meant to use it is missing, or the collection is a leftover.
///
/// Reported are local `const` variables initialized with `[]`, `new Set()` or `new Map()` that
/// are used only as the object of `push`, `unshift`, `add` and `set` calls.
pub(crate) struct WriteOnlyCollection(RuleInfo);

impl WriteOnlyCollection {
    pub(crate) fn new() -> Self {
        Self(info(
            "write-only-collection",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an array, set or map is filled but never read",
        ))
    }
}

impl Default for WriteOnlyCollection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WriteOnlyCollection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for declarator in cx.nodes_of(DECLARATOR) {
            let Some(name) = declarator.first_child().filter(|n| n.kind() == NAME) else { continue };
            let Some(value) = declarator.children().last().map(unparen).filter(|v| *v != name) else {
                continue;
            };
            let empty = (value.kind() == ARRAY_EXPR && value.children().next().is_none())
                || (value.kind() == NEW_EXPR
                    && callee(value).is_some_and(|c| matches!(c.text(), b"Set" | b"Map"))
                    && arguments(value).is_empty());
            if !empty || declarator.parent().is_none_or(|d| d.child_token(tx0_ts::kind::CONST_KW).is_none()) {
                continue;
            }
            if declarator
                .parent()
                .and_then(tx0_syntax::SyntaxNode::parent)
                .is_some_and(|p| p.kind() == tx0_ts::kind::SOURCE_FILE)
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Target::Variable(var) = scopes.resolve(name) else { continue };
            let mut uses = 0;
            let only_writes =
                scopes.references(var).filter(|r| r.access != crate::scope::Access::Declaration).all(|r| {
                    uses += 1;
                    let node = r.token.parent();
                    let Some(member_node) = node.parent().filter(|m| m.kind() == MEMBER_EXPR) else {
                        return false;
                    };
                    let Some(call) = member_node.parent().filter(|c| c.kind() == CALL_EXPR) else {
                        return false;
                    };
                    matches!(member(member_node).map(|(_, n)| n), Some("push" | "unshift" | "add" | "set"))
                        && call.parent().is_some_and(|s| s.kind() == EXPR_STMT)
                });
            if only_writes && uses > 0 {
                cx.report(
                    name,
                    format!("`{}` is filled but never read", String::from_utf8_lossy(name.text())),
                )
                .emit();
            }
        }
    }
}
