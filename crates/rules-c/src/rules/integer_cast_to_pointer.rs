use tx0_c::kind::{CAST_EXPR, TYPE_NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::types::type_of;

/// `(char *)0x40001000` or `(struct dev *)addr` with an integer `addr`: the result is
/// implementation-defined, may be misaligned or not point to an object, and hides a
/// fixed address that belongs in one named place.
///
/// The value must be a literal or a variable whose integer type the file shows; casts to
/// `uintptr_t`'s counterpart are the usual exception and are not distinguishable here.
pub(crate) struct IntegerCastToPointer(RuleInfo);

impl IntegerCastToPointer {
    pub(crate) fn new() -> Self {
        Self(info(
            "integer-cast-to-pointer",
            Tier::Strict,
            Level::Warning,
            &["smell", "cwe-587"],
            "an integer other than 0 is cast to a pointer",
        ))
    }
}

impl Default for IntegerCastToPointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IntegerCastToPointer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx.nodes_of(CAST_EXPR).collect();
        for cast in found {
            let Some(ty) = cast.child(TYPE_NAME) else { continue };
            let pointer = ty.children().any(|c| c.kind() == tx0_c::kind::POINTER_DECLARATOR);
            let Some(value) = cast.children().last().filter(|v| *v != ty) else { continue };
            if !pointer {
                continue;
            }
            let integer = match crate::facts::constant(value) {
                Some(v) => v != 0,
                None => {
                    type_of(&scopes, value).is_some_and(|t| t.derived.is_empty() && t.is_integer_or_pointer())
                }
            };
            if !integer || !as_written(&scopes, cast) {
                continue;
            }
            cx.report(cast, "an integer is cast to a pointer").emit();
        }
    }
}
