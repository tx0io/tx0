use tx0_c::kind::{FUNCTION_DEF, INLINE_KW, SPECIFIERS, STATIC_KW, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{defined_name, has_extension, info};

/// A header defines `static int helper(void) { ... }` without `inline`: every file that
/// includes the header gets its own copy of the function, and compilers warn in each file
/// that does not call it. `static inline` says the copies are intended; a function with
/// one definition belongs in a source file. Headers made to be included by one file only,
/// as generated ones often are, define such functions on purpose, so the rule is strict.
pub(crate) struct StaticFunctionInHeader(RuleInfo);

impl StaticFunctionInHeader {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-function-in-header",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a header defines a `static` function that is not `inline`, so every including file gets a copy",
        ))
    }
}

impl Default for StaticFunctionInHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticFunctionInHeader {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !has_extension(cx.path(), "h") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            if def.parent().is_none_or(|p| p.kind() != TRANSLATION_UNIT) {
                continue;
            }
            let Some(specifiers) = def.child(SPECIFIERS) else { continue };
            let static_ = specifiers.child_tokens().any(|t| t.kind() == STATIC_KW);
            let inline = specifiers.child_tokens().any(|t| t.kind() == INLINE_KW)
                || specifiers
                    .children()
                    .any(|c| String::from_utf8_lossy(c.text()).to_ascii_lowercase().contains("inline"));
            let head_end = def.children().last().map_or(def.text_range().end, |b| b.text_range().start);
            let Some(head) = cx.text().get(def.text_range().start as usize..head_end as usize) else {
                continue;
            };
            if !static_ || inline || head.contains("unused") || head.contains("inline") {
                continue;
            }
            let Some((name, at)) = defined_name(def) else { continue };
            cx.report(at, format!("the static function `{name}` is defined in a header without `inline`"))
                .note("make it `static inline`, or move it into the one source file that uses it")
                .emit();
        }
    }
}
