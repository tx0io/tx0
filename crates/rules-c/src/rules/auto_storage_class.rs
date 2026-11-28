use tx0_c::kind::{AUTO_KW, SPECIFIERS, TYPE_KEYWORDS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `auto int count;`: before C23, `auto` repeats the default for local variables; in C23
/// and C++ it means type inference instead, so the old spelling now reads differently.
pub(crate) struct AutoStorageClass(RuleInfo);

impl AutoStorageClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "auto-storage-class",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a local variable is declared with the storage class `auto`, which every local has already",
        ))
    }
}

impl Default for AutoStorageClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AutoStorageClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(SPECIFIERS)
            .filter(|s| {
                s.child_token(AUTO_KW).is_some() && s.child_tokens().any(|t| TYPE_KEYWORDS.contains(t.kind()))
            })
            .collect();
        for specifiers in found {
            let Some(keyword) = specifiers.child_token(AUTO_KW) else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(specifiers),
                "`auto` repeats the default storage of a local variable",
            )
            .emit();
        }
    }
}
