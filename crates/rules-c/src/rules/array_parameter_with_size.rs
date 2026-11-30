use tx0_c::kind::{ARRAY_DECLARATOR, LITERAL, MACRO_SPECIFIER, PARAM, STATIC_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `void fill(char buf[64])`: the parameter is a pointer whatever the length says,
/// `sizeof buf` is the size of a pointer, and callers may pass a shorter array without a
/// warning. `char buf[static 64]` or a separate length parameter states the requirement.
pub(crate) struct ArrayParameterWithSize(RuleInfo);

impl ArrayParameterWithSize {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-parameter-with-size",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a parameter is declared as an array with a length, which the compiler ignores",
        ))
    }
}

impl Default for ArrayParameterWithSize {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayParameterWithSize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(PARAM)
            .filter_map(|p| p.children().find(|c| c.kind() == ARRAY_DECLARATOR))
            // `static` makes the length a minimum the caller must pass, and a macro in the
            // brackets, as Linux's `at_least`, stands for it.
            .filter(|a| {
                a.child_token(STATIC_KW).is_none()
                    && a.child(MACRO_SPECIFIER).is_none()
                    && a.children().any(|c| c.kind() == LITERAL)
            })
            .collect();
        for array in found {
            let Some(name) = crate::syntax::declarator_name(array) else { continue };
            let shown = crate::facts::name_of(name);
            cx.report(array, format!("`{shown}` is a pointer; the length in its declaration is ignored"))
                .emit();
        }
    }
}
