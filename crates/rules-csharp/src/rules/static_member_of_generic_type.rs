use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CLASS_DECL, METHOD_DECL, NAME, PUBLIC_KW, STATIC_KW, STRUCT_DECL, TYPE_PARAMS};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, members, name_text};

use super::info;

/// A static method of `Cache<T>` has to be called as `Cache<string>.Clear()`: the type
/// arguments cannot be inferred from the call. A static method on a non-generic class, or a
/// generic method, is easier to use. Operators and methods of interfaces are left alone.
pub(crate) struct StaticMemberOfGenericType(RuleInfo);

impl StaticMemberOfGenericType {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-member-of-generic-type",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a public generic type declares a public static method, which callers must call with type arguments",
        ))
    }
}

impl Default for StaticMemberOfGenericType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticMemberOfGenericType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [CLASS_DECL, STRUCT_DECL] {
            for ty in cx.nodes_of(kind) {
                if ty.child(TYPE_PARAMS).is_none() || !has_modifier(ty, PUBLIC_KW) {
                    continue;
                }
                for method in members(ty).filter(|m| m.kind() == METHOD_DECL) {
                    if has_modifier(method, STATIC_KW) && has_modifier(method, PUBLIC_KW) {
                        let name = name_text(method);
                        let owner = name_text(ty);
                        cx.report(
                            method.child(NAME).unwrap_or(method),
                            format!("`{name}` is static in the generic type `{owner}`"),
                        )
                        .emit();
                    }
                }
            }
        }
    }
}
