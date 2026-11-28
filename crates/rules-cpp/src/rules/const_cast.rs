use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{CAST_KW, CXX_CAST_EXPR};
use tx0_rule::{Context, Rule};

use super::info;

/// Writing through a pointer or reference whose `const` was cast away is undefined when the
/// object itself is constant. A `const_cast` usually works around an interface that should
/// take a `const` argument.
pub(crate) struct ConstCast(RuleInfo);

impl ConstCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "const-cast",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "`const_cast` removes `const` or `volatile` from a value",
        ))
    }
}

impl Default for ConstCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("const_cast") {
            return;
        }
        for cast in cx.nodes_of(CXX_CAST_EXPR) {
            if cast.child_token(CAST_KW).is_none_or(|t| t.text() != b"const_cast") {
                continue;
            }
            cx.report(cast, "`const` is cast away with `const_cast`")
                .note("change the interface so that the cast is not needed")
                .emit();
        }
    }
}
