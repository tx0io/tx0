use tx0_cpp::kind::{CAST_EXPR, TYPE_NAME, VOID_KW};

use crate::cxx::text;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `(T)x` tries `const_cast`, `static_cast` and `reinterpret_cast` in turn, so a change of
/// types elsewhere can turn a harmless conversion into a reinterpretation. The named casts
/// say which conversion is meant. Casts to `void`, which discard a value, are left alone.
pub(crate) struct CStyleCast(RuleInfo);

impl CStyleCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "c-style-cast",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "a value is converted with a C-style cast, which may do a `reinterpret_cast` or remove `const` without saying so",
        ))
    }
}

impl Default for CStyleCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CStyleCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for cast in cx.nodes_of(CAST_EXPR) {
            let Some(ty) = cast.child(TYPE_NAME) else { continue };
            let to_void =
                ty.tokens().filter(|t| !t.text().is_empty()).map(tx0_syntax::SyntaxToken::kind).eq([VOID_KW]);
            if to_void {
                continue;
            }
            let written = text(cx, ty);
            cx.report(cast, format!("this C-style cast converts to `{written}`"))
                .note("use `static_cast`, or the named cast that says which conversion is meant")
                .emit();
        }
    }
}
