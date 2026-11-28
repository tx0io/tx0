use tx0_c::kind::{FUNCTION_DEF, SPECIFIERS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, defined_name, info};
use crate::scope::Scopes;

/// `compute(int n) { ... }`: a function defined without a return type returned `int` in
/// C89. C99 removed the rule, and compilers now warn or reject it; the type should be
/// written, `int` or the type actually meant.
///
/// Definitions without any specifiers count. Names in capitals are left alone, since a
/// macro that writes the head of a definition, such as `DEFINE_HANDLER(name)`, looks the
/// same to a parser that does not expand it, and so are definitions right after a macro
/// use, such as `PyAPI_FUNC(int)`, which stands for the return type.
pub(crate) struct ImplicitIntFunction(RuleInfo);

impl ImplicitIntFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "implicit-int-function",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a function is defined without a return type, which C99 no longer allows",
        ))
    }
}

impl Default for ImplicitIntFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImplicitIntFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for def in cx.nodes_of(FUNCTION_DEF) {
            if def.child(SPECIFIERS).is_some() {
                continue;
            }
            let Some((name, at)) = defined_name(def) else { continue };
            if !name.bytes().any(|b| b.is_ascii_lowercase()) || scopes.is_macro(name.as_bytes()) {
                continue;
            }
            // `PyAPI_FUNC(int)` on the line before stands for the return type.
            let previous = def.parent().and_then(|p| p.children().take_while(|c| *c != def).last());
            let after_macro = previous.is_some_and(|p| {
                p.kind() == tx0_c::kind::MACRO_INVOCATION
                    || p.kind() == tx0_syntax::SyntaxKind::ERROR
                    || p.last_token().is_some_and(|t| {
                        t.kind() != tx0_c::kind::SEMICOLON && t.kind() != tx0_c::kind::R_BRACE
                    }) && !crate::syntax::is_directive(p.kind())
            });
            if after_macro || !as_written(&scopes, def) || def.ancestors().any(|a| a.kind() == FUNCTION_DEF) {
                continue;
            }
            cx.report(at, format!("`{name}` is defined without a return type"))
                .note("C99 dropped the rule that such a function returns `int`; write the type")
                .emit();
        }
    }
}
