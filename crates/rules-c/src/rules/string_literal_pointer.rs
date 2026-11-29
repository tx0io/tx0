use tx0_c::kind::{
    CHAR_KW, CONST_KW, DECLARATION, EQ, INIT_DECLARATOR, LITERAL, NAME, POINTER_DECLARATOR, SPECIFIERS,
    STRING_LITERAL,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `char *name = "default";`: the pointer lets code write into the literal, which is
/// undefined. Declaring it `const char *` makes the compiler refuse such writes.
pub(crate) struct StringLiteralPointer(RuleInfo);

impl StringLiteralPointer {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-literal-pointer",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a pointer to non-const `char` is made to point to a string literal",
        ))
    }
}

impl Default for StringLiteralPointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringLiteralPointer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INIT_DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for init in cx.nodes_of(INIT_DECLARATOR) {
            let Some(declarator) = init.first_child().filter(|d| d.kind() == POINTER_DECLARATOR) else {
                continue;
            };
            if declarator.children().next().is_none_or(|c| c.kind() != NAME)
                || init.child_token(EQ).is_none()
                || declarator.child_tokens().any(|t| t.kind() == CONST_KW)
            {
                continue;
            }
            let Some(value) = init.children().last().map(unparen) else { continue };
            if value.kind() != LITERAL
                || value
                    .first_token()
                    .is_none_or(|t| t.kind() != STRING_LITERAL || !t.text().starts_with(b"\""))
            {
                continue;
            }
            let specifiers =
                init.parent().filter(|p| p.kind() == DECLARATION).and_then(|d| d.child(SPECIFIERS));
            let plain = specifiers.is_some_and(|s| {
                s.children().next().is_none()
                    && s.child_tokens().any(|t| t.kind() == CHAR_KW)
                    && !s.child_tokens().any(|t| t.kind() == CONST_KW)
            });
            if !plain || !as_written(&scopes, init) {
                continue;
            }
            cx.report(init, "a pointer to non-const `char` points to a string literal")
                .note("declare it `const char *`")
                .emit();
        }
    }
}
