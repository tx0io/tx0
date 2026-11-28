use tx0_c::kind::{DECLARATION, FUNCTION_DEF, L_PAREN, R_PAREN};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{DECLARATORS, recovered};
use crate::types::definition_params;

/// `int f() { ... }`: before C23, empty parentheses declare a function whose parameters are
/// not given, so calls with arguments compile without a word. `int f(void)` says that it
/// takes none, which the definition already means.
///
/// Only definitions are reported: for them, the fix to `(void)` keeps what the program does
/// and lets the compiler check the calls. A declaration with empty parentheses may stand for
/// a function defined elsewhere with parameters, so it is left alone.
pub(crate) struct EmptyParameterList(RuleInfo);

impl EmptyParameterList {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-parameter-list",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function definition has empty parentheses instead of `(void)`",
        ))
    }
}

impl Default for EmptyParameterList {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyParameterList {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(declarator) = def.children().find(|c| DECLARATORS.contains(&c.kind())) else { continue };
            let Some(params) = definition_params(declarator) else { continue };
            let tokens: Vec<_> = params.tokens().collect();
            let [open, close] = tokens.as_slice() else { continue };
            if open.kind() != L_PAREN || close.kind() != R_PAREN || params.first_child().is_some() {
                continue;
            }
            // A K&R definition declares its parameters between the parentheses and the body.
            if def.children().any(|c| c.kind() == DECLARATION) || recovered(def) {
                continue;
            }
            let Some(name) = crate::syntax::declarator_name(declarator) else { continue };
            let name = String::from_utf8_lossy(name.text()).into_owned();
            let at = open.text_range().end;
            cx.report(params, format!("`{name}` is defined with `()` instead of `(void)`"))
                .note(
                    "empty parentheses leave the parameters unspecified before C23, so calls are not checked",
                )
                .fix(
                    Applicability::Safe,
                    "write `(void)`",
                    vec![Edit {
                        span: Span::new(at, close.text_range().start),
                        replacement: "void".to_owned(),
                    }],
                )
                .emit();
        }
    }
}
