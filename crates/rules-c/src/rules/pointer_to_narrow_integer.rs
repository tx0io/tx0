use tx0_c::kind::{CAST_EXPR, SPECIFIERS, TYPE_NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::types::{specifiers_width, type_of};

/// `int id = (int)ptr;`: a pointer is converted to an integer type of 32 bits or fewer,
/// which drops the upper half of the address on 64-bit targets. Converting it back gives
/// another pointer. `intptr_t` and `uintptr_t` hold a pointer whole.
///
/// The type converted to must be written with keywords, `int`, `unsigned`, `short` or
/// `char`, and the operand must be a pointer or array as declarations in the file show it.
pub(crate) struct PointerToNarrowInteger(RuleInfo);

impl PointerToNarrowInteger {
    pub(crate) fn new() -> Self {
        Self(info(
            "pointer-to-narrow-integer",
            Tier::Strict,
            Level::Warning,
            &["bug", "cwe-704"],
            "a pointer is cast to an integer type that may be narrower than a pointer",
        ))
    }
}

impl Default for PointerToNarrowInteger {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PointerToNarrowInteger {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CAST_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for cast in cx.nodes_of(CAST_EXPR) {
            let mut children = cast.children();
            let (Some(target), Some(operand)) = (children.next(), children.next()) else { continue };
            if target.kind() != TYPE_NAME {
                continue;
            }
            let mut parts = target.children();
            let (Some(specifiers), None) = (parts.next(), parts.next()) else { continue };
            if specifiers.kind() != SPECIFIERS {
                continue;
            }
            let Some(width) = specifiers_width(specifiers).filter(|w| !w.long && w.bits <= 32) else {
                continue;
            };
            let Some(ty) = type_of(&scopes, operand) else { continue };
            if !(ty.is_pointer() || ty.is_array()) || !as_written(&scopes, cast) {
                continue;
            }
            cx.report(cast, format!("a pointer is cast to an integer of {} bits, which drops part of the address on 64-bit targets", width.bits))
                .note("`intptr_t` and `uintptr_t` hold a pointer whole")
                .emit();
        }
    }
}
