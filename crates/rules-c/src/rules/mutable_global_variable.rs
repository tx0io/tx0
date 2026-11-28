use tx0_c::kind::{
    CONST_KW, DECLARATION, EXTERN_KW, INIT_DECLARATOR, SPECIFIERS, TRANSLATION_UNIT, TYPEDEF_KW,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::{Derived, derivations};

/// `int retry_count = 3;` at file scope: state shared by every function of the file, and
/// of the program unless it is `static`, can change anywhere, which makes the code hard
/// to reason about, to test and to run in threads.
pub(crate) struct MutableGlobalVariable(RuleInfo);

impl MutableGlobalVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutable-global-variable",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a variable is defined at file scope without `const`, so any code that sees it can change it",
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
        let found: Vec<_> = cx
            .nodes_of(DECLARATION)
            .filter(|d| d.parent().is_some_and(|p| p.kind() == TRANSLATION_UNIT))
            .filter(|d| {
                d.child(SPECIFIERS).is_some_and(|s| {
                    s.child_token(EXTERN_KW).is_none()
                        && s.child_token(TYPEDEF_KW).is_none()
                        && crate::types::names_a_type(s)
                })
            })
            .collect();
        for declaration in found {
            let constant = declaration.child(SPECIFIERS).is_some_and(|s| s.child_token(CONST_KW).is_some());
            for declarator in declaration
                .children()
                .filter(|c| c.kind() == INIT_DECLARATOR)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
            {
                let Some(steps) = derivations(declarator) else { continue };
                if steps.contains(&Derived::Function) {
                    continue;
                }
                // `const char *const names[]`: the outermost pointer must be const too.
                let pointer_const = declarator
                    .descendants()
                    .filter(|n| n.kind() == tx0_c::kind::POINTER_DECLARATOR)
                    .last()
                    .is_some_and(|p| p.child_token(CONST_KW).is_some());
                let immutable = if steps.iter().any(|s| matches!(s, Derived::Pointer { .. })) {
                    pointer_const
                } else {
                    constant
                };
                if immutable {
                    continue;
                }
                let Some(name) = crate::syntax::declarator_name(declarator) else { continue };
                let shown = crate::facts::name_of(name);
                cx.report(
                    declarator,
                    format!("`{shown}` is a variable at file scope that any code can change"),
                )
                .emit();
            }
        }
    }
}
