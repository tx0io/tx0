use tx0_c::kind::{FUNCTION_DEF, SPECIFIERS, VOID_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{DECLARATORS, declarator_name, recovered};
use crate::types::{Derived, derivations};

/// `void main(void)`: the C standard defines `main` to return `int` in a hosted program;
/// with `void`, the exit status the environment sees is whatever happens to be left in a
/// register.
pub(crate) struct VoidMain(RuleInfo);

impl VoidMain {
    pub(crate) fn new() -> Self {
        Self(info(
            "void-main",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`main` is defined to return `void` instead of `int`",
        ))
    }
}

impl Default for VoidMain {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VoidMain {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(declarator) = def.children().find(|c| DECLARATORS.contains(&c.kind())) else { continue };
            if declarator_name(declarator).is_none_or(|n| n.text() != b"main") {
                continue;
            }
            if derivations(declarator).is_none_or(|d| d != [Derived::Function])
                || def.parent().is_none_or(|p| p.kind() != tx0_c::kind::TRANSLATION_UNIT)
            {
                continue;
            }
            let Some(specifiers) = def.child(SPECIFIERS) else { continue };
            let Some(void) = specifiers.child_tokens().find(|t| t.kind() == VOID_KW) else { continue };
            if recovered(def) {
                continue;
            }
            let _ = void;
            cx.report(specifiers, "`main` is defined to return `void`")
                .note("`main` returns `int`, the exit status of the program")
                .emit();
        }
    }
}
