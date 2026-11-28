use tx0_c::kind::{
    ARRAY_DECLARATOR, CASE_LABEL, ENUMERATOR, FIELD_DECLARATOR, FLOAT_LITERAL, INDEX_EXPR, INIT_DECLARATOR,
    INT_LITERAL, LITERAL, STATIC_ASSERT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;

/// `if (len > 1472)` or `timeout = 86400;`: a bare number says nothing about what it
/// stands for, and when it is used in several places they have to be found and changed
/// together. A named constant, an enumerator or a macro says both.
///
/// Literals in the initializer of a declaration, in enumerators, array lengths, bit-field
/// widths, `case` labels, macros and the index of an array are left alone, and so are
/// powers of two.
pub(crate) struct MagicNumber(RuleInfo);

impl MagicNumber {
    pub(crate) fn new() -> Self {
        Self(info(
            "magic-number",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a numeric literal other than 0, 1 or 2 appears in code without a name that says what it is",
        ))
    }
}

impl Default for MagicNumber {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MagicNumber {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx
            .nodes_of(LITERAL)
            .filter(|l| l.first_token().is_some_and(|t| t.kind() == INT_LITERAL || t.kind() == FLOAT_LITERAL))
            .collect();
        for literal in found {
            let Some(token) = literal.first_token() else { continue };
            if token.kind() == INT_LITERAL {
                let Some((value, _, _)) = crate::syntax::int_literal(token.text()) else { continue };
                if value <= 2 || value.is_power_of_two() {
                    continue;
                }
            } else {
                let text = String::from_utf8_lossy(token.text()).to_ascii_lowercase();
                let value: f64 = text.trim_end_matches(['f', 'l']).parse().unwrap_or(0.0);
                if [0.0, 0.5, 1.0, 2.0, 10.0, 100.0].contains(&value) {
                    continue;
                }
            }
            let named = literal.ancestors().any(|a| {
                [INIT_DECLARATOR, ENUMERATOR, ARRAY_DECLARATOR, FIELD_DECLARATOR, CASE_LABEL, STATIC_ASSERT]
                    .contains(&a.kind())
            }) || literal.parent().is_some_and(|p| p.kind() == INDEX_EXPR);
            if named || !super::as_written(&scopes, literal) {
                continue;
            }
            let shown = crate::facts::name_of(token);
            cx.report(literal, format!("`{shown}` is a number without a name")).emit();
        }
    }
}
