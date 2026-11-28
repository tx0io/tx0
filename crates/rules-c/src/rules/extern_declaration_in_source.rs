use tx0_c::kind::{DECLARATION, EXTERN_KW, INIT_DECLARATOR, SPECIFIERS, STRING_LITERAL, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `extern int table_size;` in a `.c` file: the declaration is a copy of one that belongs
/// in a header shared with the definition, where the compiler would check that the two
/// agree.
pub(crate) struct ExternDeclarationInSource(RuleInfo);

impl ExternDeclarationInSource {
    pub(crate) fn new() -> Self {
        Self(info(
            "extern-declaration-in-source",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a `.c` file declares a variable or function `extern` itself instead of including a header",
        ))
    }
}

impl Default for ExternDeclarationInSource {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExternDeclarationInSource {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "c") && cx.path() != "example" {
            return;
        }
        let found: Vec<_> = cx
            .nodes_of(DECLARATION)
            .filter(|d| d.parent().is_some_and(|p| p.kind() == TRANSLATION_UNIT))
            .filter(|d| {
                d.child(SPECIFIERS).is_some_and(|s| {
                    s.child_token(EXTERN_KW).is_some() && s.child_token(STRING_LITERAL).is_none()
                })
            })
            .collect();
        for declaration in found {
            let Some(declarator) = declaration
                .children()
                .find(|c| c.kind() == INIT_DECLARATOR)
                .and_then(tx0_syntax::SyntaxNode::first_child)
            else {
                continue;
            };
            let Some(name) = crate::syntax::declarator_name(declarator) else { continue };
            let shown = crate::facts::name_of(name);
            cx.report(declarator, format!("`{shown}` is declared `extern` in a source file"))
                .note("declare it in a header")
                .emit();
        }
    }
}
