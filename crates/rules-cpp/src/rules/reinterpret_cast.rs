use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{CAST_KW, CXX_CAST_EXPR};
use tx0_rule::{Context, Rule};

use super::info;

/// `reinterpret_cast` reinterprets an object's representation; accessing the result as an
/// unrelated type breaks the aliasing rules except for byte types. `std::bit_cast` copies the
/// representation safely, and `static_cast` covers the conversions the language defines.
pub(crate) struct ReinterpretCast(RuleInfo);

impl ReinterpretCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "reinterpret-cast",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "a value is converted with `reinterpret_cast`, which reads its bits as another type",
        ))
    }
}

impl Default for ReinterpretCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReinterpretCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("reinterpret_cast") {
            return;
        }
        for cast in cx.nodes_of(CXX_CAST_EXPR) {
            if cast.child_token(CAST_KW).is_none_or(|t| t.text() != b"reinterpret_cast") {
                continue;
            }
            cx.report(cast, "the value is reinterpreted with `reinterpret_cast`")
                .note("use `static_cast`, `std::bit_cast` or `std::memcpy` where they fit")
                .emit();
        }
    }
}
