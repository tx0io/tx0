use tx0_c::kind::{
    CHAR_KW, COLON, FIELD_DECL, FIELD_DECLARATOR, INT_KW, LONG_KW, SHORT_KW, SIGNED_KW, SPECIFIERS,
    UNSIGNED_KW,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `int mode : 3;`: whether a plain `int` bit-field is signed is up to the
/// implementation, so the same field holds -4 to 3 with one compiler and 0 to 7 with
/// another. `unsigned int` or `signed int` says which.
pub(crate) struct PlainIntBitField(RuleInfo);

impl PlainIntBitField {
    pub(crate) fn new() -> Self {
        Self(info(
            "plain-int-bit-field",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a bit-field is declared plain `int`, whose signedness the compiler chooses",
        ))
    }
}

impl Default for PlainIntBitField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PlainIntBitField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> =
            cx.nodes_of(FIELD_DECLARATOR).filter(|f| f.child_token(COLON).is_some()).collect();
        for field in found {
            let Some(specifiers) =
                field.parent().filter(|p| p.kind() == FIELD_DECL).and_then(|d| d.child(SPECIFIERS))
            else {
                continue;
            };
            let kinds: Vec<_> = specifiers.child_tokens().map(tx0_syntax::SyntaxToken::kind).collect();
            let plain = specifiers.children().next().is_none()
                && kinds.contains(&INT_KW)
                && ![SIGNED_KW, UNSIGNED_KW, SHORT_KW, LONG_KW, CHAR_KW].iter().any(|k| kinds.contains(k));
            if !plain {
                continue;
            }
            if crate::facts::constant(field.children().last().unwrap_or(field)) == Some(1) {
                continue;
            }
            cx.report(field, "this `int` bit-field is signed or not, as the compiler chooses").emit();
        }
    }
}
