use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{DEFINE_DIRECTIVE, HASH, HASH2, MACRO_BODY, MACRO_PARAMS, NAME};
use tx0_rule::{Context, Rule};

use super::info;

/// A macro with parameters substitutes text: arguments with side effects run as often as the
/// parameter appears, operators bind to neighbouring tokens, and nothing is type-checked.
/// `inline` functions, templates and `constexpr` functions do the same work under the rules of
/// the language. Macros that paste or stringize tokens, which functions cannot do, are left
/// alone.
pub(crate) struct FunctionLikeMacro(RuleInfo);

impl FunctionLikeMacro {
    pub(crate) fn new() -> Self {
        Self(info(
            "function-like-macro",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a function-like macro is defined, where an inline function or template would check its arguments and evaluate them once",
        ))
    }
}

impl Default for FunctionLikeMacro {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionLikeMacro {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("define") {
            return;
        }
        for directive in cx.nodes_of(DEFINE_DIRECTIVE) {
            if directive.child(MACRO_PARAMS).is_none() {
                continue;
            }
            let Some(body) = directive.child(MACRO_BODY) else { continue };
            let preprocessing = body.tokens().any(|t| t.kind() == HASH || t.kind() == HASH2);
            let Some(name) = directive.child(NAME) else { continue };
            if preprocessing || body.tokens().all(|t| t.text().is_empty()) {
                continue;
            }
            let written = String::from_utf8_lossy(name.text());
            cx.report(name, format!("`{written}` is a function-like macro"))
                .note("write an inline function, a template or a `constexpr` function")
                .emit();
        }
    }
}
