use tx0_c::kind::{
    DECLARATION, EQ, EXTERN_KW, INIT_DECLARATOR, SPECIFIERS, STATIC_KW, TRANSLATION_UNIT, TYPEDEF_KW,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{has_extension, info};
use crate::syntax::declarator_name;
use crate::types::declares_function;

/// `int retries = 3;` at the top level of a header: every file that includes the header
/// defines the variable again, and linking two of them fails with a duplicate symbol, or
/// with `-fcommon` merges them silently. A header declares the variable `extern` and one
/// source file defines it.
///
/// Declarations with an initializer and without `static`, `extern` or `typedef` count, at
/// the top level of a file ending in `.h`. Some projects keep tables in headers that one
/// source file includes, so the rule is strict.
pub(crate) struct HeaderDefinesVariable(RuleInfo);

impl HeaderDefinesVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "header-defines-variable",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a header defines a variable with external linkage, which every file including it defines again",
        ))
    }
}

impl Default for HeaderDefinesVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HeaderDefinesVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATION])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !has_extension(cx.path(), "h") {
            return;
        }
        for declaration in cx.nodes_of(DECLARATION) {
            if declaration.parent().is_none_or(|p| p.kind() != TRANSLATION_UNIT) {
                continue;
            }
            let Some(specifiers) = declaration.child(SPECIFIERS) else { continue };
            if specifiers.child_tokens().any(|t| [STATIC_KW, EXTERN_KW, TYPEDEF_KW].contains(&t.kind())) {
                continue;
            }
            if crate::syntax::recovered(declaration) || crate::syntax::has_directive(declaration) {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let Some(declarator) = init.first_child() else { continue };
                if init.child_token(EQ).is_none() || declares_function(declarator) {
                    continue;
                }
                let Some(name) = declarator_name(declarator) else { continue };
                let name = String::from_utf8_lossy(name.text()).into_owned();
                cx.report(
                    init,
                    format!("`{name}` is defined in a header, so every file that includes it defines it"),
                )
                .note("declare it `extern` here and define it in one source file, or make it `static`")
                .emit();
            }
        }
    }
}
