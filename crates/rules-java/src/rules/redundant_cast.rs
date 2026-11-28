use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{CAST_EXPR, CLASS_TYPE, PRIMITIVE_TYPE};
use tx0_rule::replace;

use crate::scope::Scopes;
use crate::types::{Type, declared_type, type_of};

/// A cast to the type an expression already has converts nothing. It suggests that the
/// author expected another type there, which is worth a look.
///
/// Reported is a cast to a primitive type, to `String` or to a box, of an expression whose
/// type, as the file shows it, is that same type. The fix removes the cast.
pub(crate) struct RedundantCast(RuleInfo);

impl RedundantCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "cast-to-own-type",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a value is cast to the type it already has",
        ))
    }
}

impl Default for RedundantCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for cast in cx.nodes_of(CAST_EXPR) {
            let Some(ty) = cast.first_child() else { continue };
            if ty.kind() != PRIMITIVE_TYPE && ty.kind() != CLASS_TYPE {
                continue;
            }
            let Some(operand) = cast.children().nth(1) else { continue };
            let Some(target) = declared_type(&scopes, ty) else { continue };
            if matches!(target, Type::Reference | Type::Array | Type::Null) {
                continue;
            }
            if type_of(&scopes, operand) == Some(target) {
                found.push((cast, operand));
            }
        }
        for (cast, operand) in found {
            let text = cx.text_of(operand).to_owned();
            cx.report(cast, "this value already has the type it is cast to")
                .fix(Applicability::Safe, "remove the cast", vec![replace(cast, text)])
                .emit();
        }
    }
}
