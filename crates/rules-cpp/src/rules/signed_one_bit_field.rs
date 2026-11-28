use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    COLON, DECLARATION, INIT_DECLARATOR, INT_KW, MEMBER_LIST, SHORT_KW, SIGNED_KW, SPECIFIERS, UNSIGNED_KW,
};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::facts::constant;
use crate::scope::Scopes;

/// `int ready : 1;`: a one-bit field of a signed type can hold only 0 and -1, so setting
/// it to 1 and testing `ready == 1` fails; and whether plain `int` is signed in a
/// bit-field depends on the compiler. `unsigned int` or `bool` holds 0 and 1.
pub(crate) struct SignedOneBitField(RuleInfo);

impl SignedOneBitField {
    pub(crate) fn new() -> Self {
        Self(info(
            "signed-one-bit-field",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a bit-field of one bit has a signed type, so it holds 0 and -1 rather than 0 and 1",
        ))
    }
}

impl Default for SignedOneBitField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SignedOneBitField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for field in cx.nodes_of(INIT_DECLARATOR) {
            if field.child_token(COLON).is_none() {
                continue;
            }
            let Some(width) = field.children().last() else { continue };
            if constant(width) != Some(1) {
                continue;
            }
            let Some(specifiers) = field
                .parent()
                .filter(|p| p.kind() == DECLARATION && p.parent().is_some_and(|l| l.kind() == MEMBER_LIST))
                .and_then(|d| d.child(SPECIFIERS))
            else {
                continue;
            };
            let tokens: Vec<_> = specifiers.child_tokens().map(tx0_syntax::SyntaxToken::kind).collect();
            let signed = specifiers.children().next().is_none()
                && !tokens.contains(&UNSIGNED_KW)
                && (tokens.contains(&INT_KW) || tokens.contains(&SIGNED_KW) || tokens.contains(&SHORT_KW));
            if !signed || !as_written(&scopes, field) {
                continue;
            }
            cx.report(field, "this one-bit field is signed and holds 0 and -1")
                .note("declare it `unsigned int` or `bool` to hold 0 and 1")
                .emit();
        }
    }
}
