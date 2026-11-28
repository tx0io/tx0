use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ACCESSOR, ASSIGN_EXPR, CONSTRUCTOR_DECL, FIELD_DECL, METHOD_DECL, NAME, NAME_REF, PROPERTY_DECL,
    STATIC_KW, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{enclosing_body, enclosing_type, has_attribute, has_modifier, members, operation};

use super::info;

/// A static field written from instance code is shared state changed per object: two
/// instances overwrite each other's value, and two threads using different instances race on
/// it. The rule reports assignments to a static field of the same type, by its simple name,
/// from a member that is not static. `[ThreadStatic]` fields are left alone.
pub(crate) struct StaticFieldSetByInstance(RuleInfo);

impl StaticFieldSetByInstance {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-field-set-by-instance",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an instance method or constructor assigns a static field, which every instance shares",
        ))
    }
}

impl Default for StaticFieldSetByInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticFieldSetByInstance {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.left.kind() != NAME_REF {
                continue;
            }
            let mut member = enclosing_body(assign);
            while let Some(m) =
                member.filter(|m| ![METHOD_DECL, CONSTRUCTOR_DECL, PROPERTY_DECL].contains(&m.kind()))
            {
                member = if m.kind() == ACCESSOR {
                    m.ancestors().find(|a| a.kind() == PROPERTY_DECL)
                } else {
                    enclosing_body(m)
                };
            }
            let Some(member) = member else { continue };
            if has_modifier(member, STATIC_KW) {
                continue;
            }
            let Some(ty) = enclosing_type(member) else { continue };
            let name = op.left.text();
            let is_static_field = members(ty).filter(|m| m.kind() == FIELD_DECL).any(|f| {
                has_modifier(f, STATIC_KW)
                    && !has_attribute(f, "ThreadStatic")
                    && f.children()
                        .filter(|d| d.kind() == VAR_DECLARATOR)
                        .any(|d| d.child(NAME).is_some_and(|n| n.text() == name))
            });
            if is_static_field
                && crate::types::declaration(op.left, name).is_some_and(|d| {
                    d.parent()
                        .and_then(tx0_syntax::SyntaxNode::parent)
                        .is_some_and(|f| f.kind() == FIELD_DECL)
                })
            {
                let shown = String::from_utf8_lossy(name).into_owned();
                cx.report(assign, format!("the static field `{shown}` is set from instance code")).emit();
            }
        }
    }
}
