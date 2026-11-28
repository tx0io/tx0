use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL, METHOD_DECL, SEALED_KW, STATIC_KW, THIS_EXPR, VIRTUAL_KW,
};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, enclosing_body, has_modifier, members, name};

/// When a constructor calls a virtual method, an override in a subclass runs before the
/// subclass's constructor has set its fields, so it sees them uninitialized. Sealed classes,
/// and methods that are not `virtual` or `abstract` in the class itself, are left alone.
pub(crate) struct VirtualCallInConstructor(RuleInfo);

impl VirtualCallInConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "virtual-call-in-constructor",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a constructor calls a virtual or abstract method of its own class",
        ))
    }
}

impl Default for VirtualCallInConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VirtualCallInConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for ty in cx.nodes_of(CLASS_DECL) {
            if has_modifier(ty, SEALED_KW) || has_modifier(ty, STATIC_KW) {
                continue;
            }
            let virtuals: Vec<Vec<u8>> = members(ty)
                .filter(|m| {
                    m.kind() == METHOD_DECL && (has_modifier(*m, VIRTUAL_KW) || has_modifier(*m, ABSTRACT_KW))
                })
                .filter_map(|m| name(m).map(<[u8]>::to_vec))
                .collect();
            if virtuals.is_empty() {
                continue;
            }
            for ctor in members(ty).filter(|m| m.kind() == CONSTRUCTOR_DECL) {
                for call in ctor.descendants().filter_map(Call::of) {
                    if enclosing_body(call.node).is_none_or(|b| b.id() != ctor.id()) {
                        continue;
                    }
                    if call.receiver.is_some_and(|r| r.kind() != THIS_EXPR)
                        || !virtuals.iter().any(|v| v.as_slice() == call.name.text())
                    {
                        continue;
                    }
                    let shown = String::from_utf8_lossy(call.name.text()).into_owned();
                    cx.report(call.node, format!("the constructor calls the virtual method `{shown}`, which a subclass may override")).emit();
                }
            }
        }
    }
}
