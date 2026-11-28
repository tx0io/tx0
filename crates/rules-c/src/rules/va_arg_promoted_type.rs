use tx0_c::kind::{BOOL_KW, CHAR_KW, FLOAT_KW, SHORT_KW, TYPE_NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::facts::Calls;

/// `va_arg(ap, char)`, `short` or `float`: arguments in the `...` part are promoted, a
/// `char` or `short` to `int` and a `float` to `double`, so they never arrive as the type
/// asked for and the behaviour is undefined. Reading the promoted type and converting it
/// works.
pub(crate) struct VaArgPromotedType(RuleInfo);

impl VaArgPromotedType {
    pub(crate) fn new() -> Self {
        Self(info(
            "va-arg-promoted-type",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`va_arg` reads a type that default argument promotion never passes, which is undefined",
        ))
    }
}

impl Default for VaArgPromotedType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VaArgPromotedType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in Calls::named(cx, &[b"va_arg"]) {
            let Some(ty) = call.args.child(TYPE_NAME) else { continue };
            if ty.children().any(|c| crate::syntax::DECLARATORS.contains(&c.kind())) {
                continue;
            }
            let Some(keyword) =
                ty.tokens().find(|t| [CHAR_KW, SHORT_KW, FLOAT_KW, BOOL_KW].contains(&t.kind()))
            else {
                continue;
            };
            let promoted = if keyword.kind() == FLOAT_KW { "double" } else { "int" };
            let shown = crate::syntax::one_line(cx, ty);
            cx.report(ty, format!("`{shown}` arrives promoted to `{promoted}`, so `va_arg` cannot read it"))
                .emit();
        }
    }
}
