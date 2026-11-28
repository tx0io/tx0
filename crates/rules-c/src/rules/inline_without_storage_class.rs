use tx0_c::kind::{EXTERN_KW, FUNCTION_DEF, INLINE_KW, SPECIFIERS, STATIC_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `inline int twice(int x) { ... }` in a source file: in C99 and later this is an inline
/// definition only, and no object code is emitted for the function; where the compiler
/// does not inline a call, the link fails, or picks up another definition. `static inline`
/// is what is usually meant. Code built with the GNU 89 rules for `inline`, as some
/// kernels are, gets an external definition and is not affected.
pub(crate) struct InlineWithoutStorageClass(RuleInfo);

impl InlineWithoutStorageClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "inline-without-storage-class",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a function in a `.c` file is defined `inline` without `static` or `extern`, which provides no external definition",
        ))
    }
}

impl Default for InlineWithoutStorageClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InlineWithoutStorageClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "c") && cx.path() != "example" {
            return;
        }
        let found: Vec<_> = cx
            .nodes_of(FUNCTION_DEF)
            .filter(|f| {
                f.child(SPECIFIERS).is_some_and(|s| {
                    s.child_token(INLINE_KW).is_some_and(|t| t.text() == b"inline")
                        && s.child_token(STATIC_KW).is_none()
                        && s.child_token(EXTERN_KW).is_none()
                })
            })
            .collect();
        for def in found {
            let Some((name, node)) = super::defined_name(def) else { continue };
            if name == "main" {
                continue;
            }
            cx.report(
                node,
                format!("`{name}` is `inline` without `static`, so no definition of it may be emitted"),
            )
            .note("declare it `static inline`")
            .emit();
        }
    }
}
