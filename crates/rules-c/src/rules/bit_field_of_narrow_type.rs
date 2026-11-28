use tx0_c::kind::{CHAR_KW, COLON, FIELD_DECL, FIELD_DECLARATOR, LONG_KW, SHORT_KW, SPECIFIERS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `unsigned char kind : 4;`: the standard defines bit-fields of `int`, `signed int`,
/// `unsigned int` and `bool`; other types are an extension whose layout and signedness
/// vary between compilers.
pub(crate) struct BitFieldOfNarrowType(RuleInfo);

impl BitFieldOfNarrowType {
    pub(crate) fn new() -> Self {
        Self(info(
            "bit-field-of-narrow-type",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a bit-field is declared with `char`, `short` or `long`, types the standard leaves to the implementation for bit-fields",
        ))
    }
}

impl Default for BitFieldOfNarrowType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BitFieldOfNarrowType {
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
            let Some(keyword) =
                specifiers.child_tokens().find(|t| [CHAR_KW, SHORT_KW, LONG_KW].contains(&t.kind()))
            else {
                continue;
            };
            let shown = crate::facts::name_of(keyword);
            cx.report(
                field,
                format!("a bit-field of type `{shown}` is an extension with layout chosen by the compiler"),
            )
            .emit();
        }
    }
}
