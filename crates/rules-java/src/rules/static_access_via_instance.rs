use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{
    CLASS_TYPE, DECLARATOR, FIELD_ACCESS, FIELD_DECL, METHOD_DECL, NAME, NAME_REF, STATIC_KW,
};
use tx0_rule::replace;
use tx0_syntax::SyntaxNode;

use crate::decl;
use crate::scope::Scopes;
use crate::syntax::Call;

/// `counter.total` and `task.create()` read as if they used the object in the variable,
/// but a static member belongs to the class: the variable's value plays no part and may
/// even be null. Writing the class name says so.
///
/// Reported is a field access or call through a variable whose declared type is a class of
/// this file, of a member that class declares `static`. The fix writes the class name.
pub(crate) struct StaticAccessViaInstance(RuleInfo);

impl StaticAccessViaInstance {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-access-via-instance",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a static member of a class of this file is reached through a variable, as if it belonged to the object",
        ))
    }
}

impl Default for StaticAccessViaInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticAccessViaInstance {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        let visit = |receiver: SyntaxNode<'_>,
                     member: &[u8],
                     method: bool,
                     found: &mut Vec<(tx0_syntax::NodeId, String)>| {
            if receiver.kind() != NAME_REF {
                return;
            }
            let Some(var) = scopes.variable_of(receiver) else { return };
            let Some(ty) = var.ty.filter(|t| t.kind() == CLASS_TYPE) else { return };
            let Some(class_name) = decl::simple_name(ty) else { return };
            let Some(class) = super::local_types::declared(cx, class_name) else { return };
            let is_static = decl::members(class).any(|m| {
                if method {
                    m.kind() == METHOD_DECL
                        && decl::name(m) == Some(member)
                        && decl::members(class)
                            .filter(|o| o.kind() == METHOD_DECL && decl::name(*o) == Some(member))
                            .all(|o| decl::has_modifier(o, STATIC_KW))
                } else {
                    m.kind() == FIELD_DECL
                        && decl::has_modifier(m, STATIC_KW)
                        && m.children().any(|d| {
                            d.kind() == DECLARATOR && d.child(NAME).is_some_and(|n| n.text() == member)
                        })
                }
            });
            if is_static {
                found.push((receiver.id(), String::from_utf8_lossy(class_name).into_owned()));
            }
        };
        for access in cx.nodes_of(FIELD_ACCESS) {
            let (Some(receiver), Some(name)) = (access.first_child(), access.last_token()) else { continue };
            visit(receiver, name.text(), false, &mut found);
        }
        for call_node in cx.nodes_of(tx0_java::kind::METHOD_CALL) {
            let Some(call) = Call::of(call_node) else { continue };
            let Some(receiver) = call.receiver else { continue };
            visit(receiver, call.name.text(), true, &mut found);
        }
        found.sort();
        let tree = cx.tree();
        for (id, class) in found {
            let receiver = tree.node(id);
            cx.report(receiver, format!("this static member belongs to `{class}`, not to the object"))
                .fix(Applicability::Safe, "write the class name", vec![replace(receiver, class.clone())])
                .emit();
        }
    }
}
