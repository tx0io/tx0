use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{FUNCTION_DEF, INLINE_KW, SPECIFIERS, STATIC_KW};
use tx0_rule::{Context, Rule};

use super::{defined_name, info};
use crate::syntax::recovered;

/// A `static` function can be called only from its own file, so one that the file never
/// names is dead code.
///
/// Only source files count, not headers, and not `inline` functions or ones marked as
/// possibly unused; the name must occur nowhere else in the code of the file, also not in
/// macros or in branches of conditional directives that are not read.
pub(crate) struct UnusedStaticFunction(RuleInfo);

impl UnusedStaticFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-static-function",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `static` function is defined but never used in its file",
        ))
    }
}

impl Default for UnusedStaticFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedStaticFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "c") {
            return;
        }
        let defs: Vec<_> = cx
            .nodes_of(FUNCTION_DEF)
            .filter(|d| {
                d.child(SPECIFIERS).is_some_and(|s| {
                    s.child_tokens().any(|t| t.kind() == STATIC_KW)
                        && !s.child_tokens().any(|t| t.kind() == INLINE_KW)
                })
            })
            .collect();
        if defs.is_empty() {
            return;
        }
        let mut names: Vec<&[u8]> =
            defs.iter().filter_map(|d| defined_name(*d)).map(|(_, n)| n.text()).collect();
        names.sort_unstable();
        names.dedup();
        let counts = super::unused_label::uses(cx.tree(), &names);
        for def in defs {
            let Some((name, at)) = defined_name(def) else { continue };
            let Ok(index) = names.binary_search(&at.text()) else { continue };
            let head_end = def.children().last().map_or(def.text_range().end, |b| b.text_range().start);
            let Some(head) = cx.text().get(def.text_range().start as usize..head_end as usize) else {
                continue;
            };
            if counts[index] > 1
                || head.contains("used")
                || recovered(def)
                || def.parent().is_none_or(|p| p.kind() != tx0_cpp::kind::TRANSLATION_UNIT)
            {
                continue;
            }
            cx.report(at, format!("the static function `{name}` is never used")).emit();
        }
    }
}
