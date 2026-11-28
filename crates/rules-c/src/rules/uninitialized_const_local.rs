use tx0_c::kind::{
    COMPOUND_STMT, CONST_KW, DECLARATION, EQ, EXTERN_KW, INIT_DECLARATOR, SPECIFIERS, STATIC_KW, TYPEDEF_KW,
    VOLATILE_KW,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::derivations;

/// `const int limit;` in a function: the variable cannot be assigned, and without an
/// initializer its value stays indeterminate, so every read of it is a bug. Usually the
/// initializer was forgotten.
///
/// Blocks given to a macro, which may make them the body of a struct, are left alone.
pub(crate) struct UninitializedConstLocal(RuleInfo);

impl UninitializedConstLocal {
    pub(crate) fn new() -> Self {
        Self(info(
            "uninitialized-const-local",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `const` local variable is declared without an initializer and can never get a value",
        ))
    }
}

impl Default for UninitializedConstLocal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UninitializedConstLocal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(DECLARATION)
            .filter(|d| d.parent().is_some_and(|p| p.kind() == COMPOUND_STMT))
            .filter(|d| {
                d.child(SPECIFIERS).is_some_and(|s| {
                    s.child_token(CONST_KW).is_some()
                        && [EXTERN_KW, STATIC_KW, TYPEDEF_KW, VOLATILE_KW]
                            .iter()
                            .all(|k| s.child_token(*k).is_none())
                })
            })
            .collect();
        for declaration in found {
            // A definition without a type, as `NAME(x) { ... }` reads, is a macro that may
            // make a struct of the block.
            let typeless =
                crate::facts::function_of(declaration).is_none_or(|f| f.child(SPECIFIERS).is_none());
            let macro_made = typeless
                || declaration.ancestors().any(|a| a.kind() == tx0_c::kind::MACRO_STMT)
                || declaration
                    .child(SPECIFIERS)
                    .is_some_and(|s| s.children().any(|c| c.kind() == tx0_c::kind::MACRO_SPECIFIER));
            if macro_made
                || crate::syntax::recovered(declaration)
                || crate::syntax::has_directive(declaration)
            {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                if init.child_token(EQ).is_some() || init.children().nth(1).is_some() {
                    continue;
                }
                let Some(declarator) = init.first_child() else { continue };
                if !derivations(declarator).is_some_and(|d| d.is_empty()) {
                    continue;
                }
                let Some(name) = crate::syntax::declarator_name(declarator) else { continue };
                let shown = crate::facts::name_of(name);
                cx.report(
                    init,
                    format!("`{shown}` is `const` but has no initializer, so it never gets a value"),
                )
                .emit();
            }
        }
    }
}
