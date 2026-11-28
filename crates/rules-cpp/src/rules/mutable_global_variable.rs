use tx0_cpp::kind::{
    ARRAY_DECLARATOR, CONST_KW, CONSTEXPR_KW, DECLARATION, DECLARATION_LIST, EQ, EXTERN_KW, FRIEND_KW,
    INIT_DECLARATOR, NAME, POINTER_DECLARATOR, TRANSLATION_UNIT, TYPEDEF_KW, USING_KW,
};

use crate::cxx::has_keyword;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Mutable globals couple every function that touches them, make the order of initialization
/// across files matter and need locks once threads share them. A constant, a function-local
/// `static` or an object passed where it is needed keeps the state contained. Declarations
/// with `extern` and no initializer, which refer to a variable defined elsewhere, are left
/// alone.
pub(crate) struct MutableGlobalVariable(RuleInfo);

impl MutableGlobalVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutable-global-variable",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a variable at namespace scope is not `const`, so any code in the program can change it",
        ))
    }
}

impl Default for MutableGlobalVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutableGlobalVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for declaration in cx.nodes_of(DECLARATION) {
            let top = declaration
                .parent()
                .is_some_and(|p| p.kind() == TRANSLATION_UNIT || p.kind() == DECLARATION_LIST);
            if !top {
                continue;
            }
            let specifiers = declaration.child(tx0_cpp::kind::SPECIFIERS);
            if [CONST_KW, CONSTEXPR_KW, TYPEDEF_KW, FRIEND_KW, USING_KW]
                .iter()
                .any(|k| has_keyword(specifiers, *k))
                || specifiers.is_none_or(|s| !crate::types::names_a_type(s))
            {
                continue;
            }
            let external = has_keyword(specifiers, EXTERN_KW);
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let Some(declarator) = init.first_child() else { continue };
                let variable = [NAME, ARRAY_DECLARATOR].contains(&declarator.kind())
                    || (declarator.kind() == POINTER_DECLARATOR
                        && !declarator.descendants().any(|d| d.kind() == tx0_cpp::kind::FUNCTION_DECLARATOR));
                let declared_only = external && init.child_token(EQ).is_none();
                let const_pointer =
                    declarator.kind() == POINTER_DECLARATOR && declarator.child_token(CONST_KW).is_some();
                if !variable || declared_only || const_pointer {
                    continue;
                }
                let Some(name) = crate::syntax::declarator_name(declarator) else { continue };
                let written = String::from_utf8_lossy(name.text());
                cx.report(init, format!("the global `{written}` can be changed from anywhere"))
                    .note("make it `const` or `constexpr`, or keep the state in an object or a function")
                    .emit();
            }
        }
    }
}
