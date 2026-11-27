use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ANNOTATION, ARRAY_INIT, DECLARATOR, DIM_EXPR, ENUM_CONSTANT, FIELD_DECL, FINAL_KW, FLOAT_LITERAL,
    INT_LITERAL, LITERAL, METHOD_DECL, MINUS, PREFIX_EXPR, STATIC_KW, SWITCH_LABEL,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{has_modifier, name_of};

/// A number such as `86400` or `0.15` in the middle of code says nothing about what it
/// stands for, and when it changes, every copy has to be found. A named constant says what
/// it is and keeps it in one place.
///
/// Not reported: -1, 0, 1 and 2 and their floating-point forms; numbers that initialize a
/// constant, a `static final` field; numbers in annotations, `case` labels, enum constant
/// arguments, array sizes and array initializers; and numbers inside `hashCode` methods,
/// where multipliers such as 31 are customary.
pub(crate) struct MagicNumber(RuleInfo);

impl MagicNumber {
    pub(crate) fn new() -> Self {
        Self(info(
            "inline-numeric-literal",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a numeric literal other than a small common one is written inline instead of named",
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
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            if token.kind() != INT_LITERAL && token.kind() != FLOAT_LITERAL {
                continue;
            }
            let text = String::from_utf8_lossy(token.text()).to_ascii_lowercase().replace('_', "");
            let value = text.trim_end_matches(['l', 'f', 'd']);
            if matches!(value, "0" | "1" | "2" | "0.0" | "1.0" | "2.0" | "0." | "1." | "2." | ".5" | "0.5") {
                continue;
            }
            if exempt(literal) {
                continue;
            }
            let negative =
                literal.parent().filter(|p| p.kind() == PREFIX_EXPR && p.child_token(MINUS).is_some());
            if negative.is_some() && value == "1" {
                continue;
            }
            found.push((negative.unwrap_or(literal), cx.text_of(negative.unwrap_or(literal)).to_owned()));
        }
        for (node, text) in found {
            cx.report(node, format!("the number `{text}` is written inline")).emit();
        }
    }
}

/// Whether a literal stands where numbers are customary: in a constant, an annotation, a
/// case label, an enum constant's arguments, an array size or initializer, or `hashCode`.
fn exempt(literal: SyntaxNode<'_>) -> bool {
    for a in literal.ancestors() {
        let kind = a.kind();
        if [ANNOTATION, SWITCH_LABEL, ENUM_CONSTANT, DIM_EXPR, ARRAY_INIT].contains(&kind) {
            return true;
        }
        if kind == DECLARATOR {
            let field = a.parent().filter(|p| p.kind() == FIELD_DECL);
            if field.is_some_and(|f| has_modifier(f, STATIC_KW) && has_modifier(f, FINAL_KW)) {
                return true;
            }
        }
        if kind == METHOD_DECL {
            return name_of(a) == Some("hashCode");
        }
    }
    false
}
