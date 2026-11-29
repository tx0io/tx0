use tx0_c::kind::{DECLARATION, INIT_DECLARATOR, REGISTER_KW, SPECIFIERS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::recovered;

/// `register int i;`: compilers choose registers on their own, so the keyword only
/// forbids taking the variable's address. Variables bound to a register with `asm` are
/// left alone.
pub(crate) struct RegisterStorage(RuleInfo);

impl RegisterStorage {
    pub(crate) fn new() -> Self {
        Self(info(
            "register-storage",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a local variable is declared `register`",
        ))
    }
}

impl Default for RegisterStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegisterStorage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATION])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for declaration in cx.nodes_of(DECLARATION) {
            let Some(specifiers) = declaration.child(SPECIFIERS) else { continue };
            let Some(keyword) = specifiers.child_tokens().find(|t| t.kind() == REGISTER_KW) else { continue };
            let bound = declaration
                .children()
                .filter(|c| c.kind() == INIT_DECLARATOR)
                .any(|d| d.children().any(|c| c.kind() == tx0_c::kind::ASM_LABEL));
            if bound || recovered(declaration) {
                continue;
            }
            let range = keyword.text_range();
            let symbol = crate::symbol(declaration);
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                symbol,
                "`register` has no effect but to forbid taking the address",
            )
            .emit();
        }
    }
}
