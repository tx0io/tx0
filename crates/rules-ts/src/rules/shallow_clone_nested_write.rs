use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ASSIGN_EXPR, CALL_EXPR, MEMBER_EXPR, NAME, NAME_REF};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{callee, operation, unparen};

/// `_.clone(obj)` and `{ ...obj }` copy only the top level: nested objects are shared
/// with the original. Assigning to `copy.a.b` therefore changes `obj.a.b` too. A deep copy,
/// `_.cloneDeep` or `structuredClone`, keeps them apart.
///
/// Reported are assignments to a property two or more levels down of a `const` initialized
/// with `_.clone`, `lodash.clone` or `clone` imported from Lodash or Underscore.
pub(crate) struct ShallowCloneNestedWrite(RuleInfo);

impl ShallowCloneNestedWrite {
    pub(crate) fn new() -> Self {
        Self(info(
            "shallow-clone-nested-write",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a nested property of a shallow copy is changed, which changes the original object as well",
        ))
    }
}

impl Default for ShallowCloneNestedWrite {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShallowCloneNestedWrite {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("clone") || !(text.contains("lodash") || text.contains("underscore")) {
            return;
        }
        let scopes = Scopes::of(cx);
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            let target = unparen(op.left);
            if target.kind() != MEMBER_EXPR {
                continue;
            }
            let mut root = target;
            let mut depth = 0;
            while root.kind() == MEMBER_EXPR || root.kind() == tx0_ts::kind::INDEX_EXPR {
                let Some(inner) = root.first_child() else { break };
                root = unparen(inner);
                depth += 1;
            }
            if depth < 2 || root.kind() != NAME_REF {
                continue;
            }
            let Target::Variable(var) = scopes.resolve(root) else { continue };
            let shallow = scopes.bindings(var).any(|b| {
                b.kind == crate::scope::BindingKind::Const
                    && b.node.first_child().is_some_and(|n| n.kind() == NAME)
                    && b.node.children().last().map(unparen).is_some_and(|v| {
                        v.kind() == CALL_EXPR
                            && callee(v)
                                .is_some_and(|c| matches!(c.text(), b"_.clone" | b"lodash.clone" | b"clone"))
                    })
            });
            if shallow {
                cx.report(
                    target,
                    "this changes a nested object that the shallow copy shares with the original",
                )
                .emit();
            }
        }
    }
}
