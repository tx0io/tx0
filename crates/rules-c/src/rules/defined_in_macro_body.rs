use tx0_c::kind::DEFINE_DIRECTIVE;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::directives::Define;

/// `#define HAS_SSL defined(USE_OPENSSL)` and later `#if HAS_SSL`: when `defined` comes
/// out of a macro expansion in a condition, the behaviour is undefined; compilers differ
/// in whether they evaluate it. Testing the macros directly is portable.
pub(crate) struct DefinedInMacroBody(RuleInfo);

impl DefinedInMacroBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "defined-in-macro-body",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a macro body uses `defined`, whose meaning after expansion in `#if` is undefined",
        ))
    }
}

impl Default for DefinedInMacroBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefinedInMacroBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(DEFINE_DIRECTIVE)
            .filter_map(Define::of)
            .filter(|d| d.body_tokens().iter().any(|t| t.text() == b"defined"))
            .collect();
        for define in found {
            let name = String::from_utf8_lossy(define.name.text()).into_owned();
            cx.report(
                define.node,
                format!("`{name}` expands to `defined`, which is undefined in a condition"),
            )
            .note("write the test in each `#if`, or define the macro to 0 or 1 in a conditional block")
            .emit();
        }
    }
}
