use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARRAY_TYPE, CAST_EXPR, CLASS_TYPE};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::simple_name;
use crate::syntax::{Call, one_line, unparen};

/// `(String[]) names.toArray()` fails with a `ClassCastException`: `toArray()` without an
/// argument always creates an `Object[]`, whatever the collection holds, and an `Object[]`
/// cannot be cast to a more specific array type. `names.toArray(new String[0])` creates an
/// array of the right type.
///
/// A cast to an array of a type variable, as `(E[])`, is unchecked and does not fail, and is
/// left alone.
pub(crate) struct UntypedToArrayCast(RuleInfo);

impl UntypedToArrayCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "untyped-to-array-cast",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the `Object[]` from `toArray()` is cast to a more specific array type",
        ))
    }
}

impl Default for UntypedToArrayCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UntypedToArrayCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CAST_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for cast in cx.nodes_of(CAST_EXPR) {
            let Some(ty) = cast.first_child().filter(|t| t.kind() == ARRAY_TYPE) else { continue };
            let Some(element) = ty.first_child().filter(|e| e.kind() == CLASS_TYPE) else { continue };
            if simple_name(element).is_none_or(|n| n == b"Object" || type_variable(cx, n))
                || ty.children().filter(|c| c.kind() == tx0_java::kind::DIMS).count() != 1
            {
                continue;
            }
            let Some(operand) = cast.children().nth(1).map(unparen) else { continue };
            let Some(call) = Call::of(operand) else { continue };
            if !call.named("toArray") || call.arg_count() != 0 || call.receiver.is_none() {
                continue;
            }
            let shown = one_line(cx, ty);
            cx.report(cast, format!("the `Object[]` from `toArray()` cannot be cast to `{shown}`"))
                .note("pass an array of the element type, as `toArray(new T[0])`")
                .emit();
        }
    }
}

/// Whether a type parameter of this name is declared in the file: a cast to an array of a
/// type variable is unchecked and does not fail.
fn type_variable(cx: &Context<'_>, name: &[u8]) -> bool {
    cx.nodes_of(tx0_java::kind::TYPE_PARAM).any(|p| crate::decl::name(p) == Some(name))
}
