use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    CLASS_DECL, METHOD_DECL, NAME, OVERRIDE_KW, PARAM, PARAM_LIST, RECORD_DECL, STRUCT_DECL,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, members, name, name_text};

use super::info;

/// Hash-based collections find an object by its hash code and then confirm with `Equals`.
/// Two objects that are equal must have the same hash code; a type that redefines one
/// without the other breaks dictionaries and sets, which then miss keys that are present.
/// The rule reports `Equals` without `GetHashCode`; the other way round only makes hashing
/// coarser or finer and stays correct.
pub(crate) struct EqualsWithoutGetHashCode(RuleInfo);

impl EqualsWithoutGetHashCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-without-get-hash-code",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a type overrides `Equals` but not `GetHashCode`, so equal objects may hash differently",
        ))
    }
}

impl Default for EqualsWithoutGetHashCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsWithoutGetHashCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Equals"]) {
            return;
        }
        for kind in [CLASS_DECL, STRUCT_DECL, RECORD_DECL] {
            for ty in cx.nodes_of(kind) {
                let overrides = |wanted: &[u8], params: usize| {
                    members(ty).find(|m| {
                        m.kind() == METHOD_DECL
                            && has_modifier(*m, OVERRIDE_KW)
                            && name(*m) == Some(wanted)
                            && m.child(PARAM_LIST)
                                .map_or(0, |l| l.children().filter(|p| p.kind() == PARAM).count())
                                == params
                    })
                };
                let (equals, hash) = (overrides(b"Equals", 1), overrides(b"GetHashCode", 0));
                let type_name = name_text(ty);
                if let (Some(e), None) = (equals, hash)
                    && kind != RECORD_DECL
                {
                    cx.report(
                        e.child(NAME).unwrap_or(e),
                        format!("`{type_name}` overrides `Equals` but not `GetHashCode`"),
                    )
                    .emit();
                }
            }
        }
    }
}
