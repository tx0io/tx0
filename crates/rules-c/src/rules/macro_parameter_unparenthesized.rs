use tx0_c::kind::{
    AMP, CARET, COMMA, DEFINE_DIRECTIVE, EQ2, GT, GT_EQ, GT2, IDENT, INT_LITERAL, L_PAREN, LT, LT_EQ, LT2,
    MACRO_BODY, MACRO_PARAMS, MINUS, NEQ, PERCENT, PIPE, PLUS, R_PAREN, SLASH, STAR, TILDE,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxKind, SyntaxToken};

use super::info;

/// `#define SQUARE(x) x * x`: the argument replaces the parameter as text, so
/// `SQUARE(a + 1)` becomes `a + 1 * a + 1`. Parentheses around each use of the parameter,
/// `(x) * (x)`, keep the argument whole.
///
/// The body must consist only of names, integer literals, parentheses and arithmetic or
/// bitwise operators, so that it is an expression and not a statement or a declaration.
pub(crate) struct MacroParameterUnparenthesized(RuleInfo);

impl MacroParameterUnparenthesized {
    pub(crate) fn new() -> Self {
        Self(info(
            "macro-parameter-unparenthesized",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a parameter of a macro is used next to an operator without parentheses around it",
        ))
    }
}

impl Default for MacroParameterUnparenthesized {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MacroParameterUnparenthesized {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DEFINE_DIRECTIVE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for define in cx.nodes_of(DEFINE_DIRECTIVE) {
            let Some(params) = define.child(MACRO_PARAMS) else { continue };
            let Some(body) = define.child(MACRO_BODY) else { continue };
            let names: Vec<&[u8]> =
                params.tokens().filter(|t| t.kind() == IDENT).map(tx0_syntax::SyntaxToken::text).collect();
            let tokens: Vec<_> = body.tokens().collect();
            if names.is_empty() || !expression(&tokens) {
                continue;
            }
            let bare = tokens.iter().enumerate().find(|(i, t)| {
                t.kind() == IDENT
                    && names.contains(&t.text())
                    && (tokens.get(i + 1).is_some_and(|n| binary_operator(n.kind()))
                        || i.checked_sub(1)
                            .and_then(|p| tokens.get(p))
                            .is_some_and(|p| binary_operator(p.kind()) || p.kind() == TILDE))
            });
            let Some((_, parameter)) = bare else { continue };
            let Some(name) = define.children().find(|c| c.kind() == tx0_c::kind::NAME) else { continue };
            let text = String::from_utf8_lossy(name.text()).into_owned();
            let param = String::from_utf8_lossy(parameter.text()).into_owned();
            let range = parameter.text_range();
            cx.report_span(tx0_diagnostics::Span::new(range.start, range.end), String::new(), format!("`{param}` is used without parentheses in the body of `{text}`"))
                .note("an argument with an operator of lower precedence comes apart; write the parameter in parentheses")
                .emit();
        }
    }
}

/// Whether a kind is an operator that takes two operands, or may.
pub(crate) fn binary_operator(kind: SyntaxKind) -> bool {
    [PLUS, MINUS, STAR, SLASH, PERCENT, LT2, GT2, AMP, PIPE, CARET, LT, GT, LT_EQ, GT_EQ, EQ2, NEQ]
        .contains(&kind)
}

/// Whether tokens are an expression of names, integer literals, parentheses and
/// operators only, with balanced parentheses and at least one operator.
pub(crate) fn expression(tokens: &[SyntaxToken<'_>]) -> bool {
    let mut depth: i32 = 0;
    let mut operator = false;
    let mut previous_value = false;
    for token in tokens {
        let kind = token.kind();
        if kind == L_PAREN {
            // A name followed by `(` is a call, whose arguments may be anything.
            if previous_value {
                return false;
            }
            depth += 1;
            previous_value = false;
        } else if kind == R_PAREN {
            depth -= 1;
            if depth < 0 {
                return false;
            }
            previous_value = true;
        } else if kind == IDENT || kind == INT_LITERAL {
            if previous_value {
                return false;
            }
            previous_value = true;
        } else if binary_operator(kind) || kind == TILDE {
            operator |= binary_operator(kind);
            previous_value = false;
        } else {
            let _ = COMMA;
            return false;
        }
    }
    depth == 0 && operator && !tokens.is_empty()
}
