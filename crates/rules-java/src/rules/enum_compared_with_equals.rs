use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{ENUM_DECL, FIELD_ACCESS};
use tx0_rule::replace;
use tx0_syntax::SyntaxNode;

use super::support::calls_named;
use crate::syntax::unparen;

/// Each enum constant exists once, so `==` compares enums correctly. Unlike `equals`, it
/// does not throw on a null receiver and does not compile when the two sides are of
/// unrelated types.
///
/// Reported is `equals` with a constant of an enum declared in this file, or of
/// `TimeUnit`, `ChronoUnit`, `DayOfWeek`, `Month` or `RoundingMode`, on either side. The
/// fix writes `==`; it is a suggestion, since a null receiver no longer throws.
pub(crate) struct EnumComparedWithEquals(RuleInfo);

impl EnumComparedWithEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "enum-compared-with-equals",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an enum constant is compared with `equals`, where `==` compares it as well and is checked by the compiler",
        ))
    }
}

impl Default for EnumComparedWithEquals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumComparedWithEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["equals"]) {
            if call.arg_count() != 1 || node.parent().is_some_and(|p| crate::syntax::negates(p)) {
                continue;
            }
            let (Some(receiver), Some(arg)) =
                (call.receiver.map(unparen), call.arguments().next().map(unparen))
            else {
                continue;
            };
            if enum_constant(cx, receiver) || enum_constant(cx, arg) {
                found.push((node, receiver, arg));
            }
        }
        for (node, receiver, arg) in found {
            let text = format!("{} == {}", cx.text_of(receiver), cx.text_of(arg));
            cx.report(node, "enum constants compare with `==`")
                .fix(Applicability::Unsafe, "compare with ==", vec![replace(node, text)])
                .emit();
        }
    }
}

/// Whether an expression names a constant of a known enum: `Color.RED` for an enum of this
/// file, or one of a few JDK enums.
fn enum_constant(cx: &Context<'_>, expr: SyntaxNode<'_>) -> bool {
    if expr.kind() != FIELD_ACCESS {
        return false;
    }
    let Some(owner) = expr.first_child().filter(|o| o.kind() == tx0_java::kind::NAME_REF) else {
        return false;
    };
    let name = owner.text();
    if matches!(name, b"TimeUnit" | b"ChronoUnit" | b"DayOfWeek" | b"Month" | b"RoundingMode") {
        return true;
    }
    super::local_types::declared(cx, name).is_some_and(|d| d.kind() == ENUM_DECL)
}
