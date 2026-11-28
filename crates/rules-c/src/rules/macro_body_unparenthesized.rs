use tx0_c::kind::{DEFINE_DIRECTIVE, IDENT, INT_LITERAL, L_PAREN, MACRO_BODY, MACRO_PARAMS, R_PAREN};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxToken;

use super::info;

/// `#define SIZE HEADER + 16`: wherever the macro is used, its text replaces the name, so
/// `SIZE * 2` becomes `HEADER + 16 * 2`. Parentheses around the whole body keep it one
/// value.
///
/// The body must consist only of names, integer literals, parentheses and arithmetic or
/// bitwise operators, with one of the operators outside any parentheses.
pub(crate) struct MacroBodyUnparenthesized(RuleInfo);

impl MacroBodyUnparenthesized {
    pub(crate) fn new() -> Self {
        Self(info(
            "macro-body-unparenthesized",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a macro that stands for an expression with an operator has no parentheses around it",
        ))
    }
}

impl Default for MacroBodyUnparenthesized {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MacroBodyUnparenthesized {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DEFINE_DIRECTIVE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for define in cx.nodes_of(DEFINE_DIRECTIVE) {
            if define.child(MACRO_PARAMS).is_some() {
                continue;
            }
            let Some(body) = define.child(MACRO_BODY) else { continue };
            let tokens: Vec<_> = body.tokens().collect();
            if !super::macro_parameter_unparenthesized::expression(&tokens) {
                continue;
            }
            if !operator_outside_parentheses(&tokens) {
                continue;
            }
            let Some(name) = define.children().find(|c| c.kind() == tx0_c::kind::NAME) else { continue };
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(body, format!("the body of `{text}` is not in parentheses"))
                .note("an operator next to a use of the macro binds to part of the body; put the body in parentheses")
                .emit();
        }
    }
}

/// Whether an operator stands at the outermost level of the tokens.
fn operator_outside_parentheses(tokens: &[SyntaxToken<'_>]) -> bool {
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate() {
        let kind = token.kind();
        if kind == L_PAREN {
            depth += 1;
        } else if kind == R_PAREN {
            depth -= 1;
        } else if depth == 0 && super::macro_parameter_unparenthesized::binary_operator(kind) {
            // A leading minus is a sign, as in `-1`.
            let sign = i == 0 && kind == tx0_c::kind::MINUS;
            if !sign {
                return true;
            }
        }
        let _ = (IDENT, INT_LITERAL);
    }
    false
}
