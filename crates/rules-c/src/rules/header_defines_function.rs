use tx0_c::kind::{EXTERN_KW, FUNCTION_DEF, INLINE_KW, SPECIFIERS, STATIC_KW, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `int clamp(int x) { ... }` in a `.h` file: each source file that includes the header
/// gets its own external definition, and linking two of them fails with a duplicate
/// symbol, or, with common symbols allowed, picks one silently. The definition belongs in
/// a source file, or the function should be `static inline`.
///
/// A function whose type is written with a macro, as in `LOCAL(void) name(...)`, is left
/// alone: the macro may make it `static`.
pub(crate) struct HeaderDefinesFunction(RuleInfo);

impl HeaderDefinesFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "header-defines-function",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a header defines a function that is neither `static` nor `inline`, so every file that includes it defines the function again",
        ))
    }
}

impl Default for HeaderDefinesFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HeaderDefinesFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "h") {
            return;
        }
        let found: Vec<_> = cx
            .nodes_of(FUNCTION_DEF)
            .filter(|f| f.parent().is_some_and(|p| p.kind() == TRANSLATION_UNIT))
            .filter(|f| {
                f.child(SPECIFIERS).is_none_or(|s| {
                    [STATIC_KW, INLINE_KW, EXTERN_KW].iter().all(|k| s.child_token(*k).is_none())
                        && s.children().all(|c| c.kind() != tx0_c::kind::MACRO_SPECIFIER)
                })
            })
            .collect();
        for def in found {
            let Some((name, node)) = super::defined_name(def) else { continue };
            if !name.bytes().any(|b| b.is_ascii_lowercase()) {
                continue;
            }
            // `LOCAL(void) name(...)`: a macro before the name, which may say `static`.
            let head = &cx.text()[def.text_range().start as usize..node.text_range().start as usize];
            let macro_before = def.prev_sibling().is_some_and(|p| {
                p.kind() == tx0_c::kind::MACRO_INVOCATION && !cx.text_of(p).trim_end().ends_with(';')
            });
            if head.contains('(') || macro_before {
                continue;
            }
            cx.report(node, format!("`{name}` is defined in a header without `static` or `inline`")).emit();
        }
    }
}
