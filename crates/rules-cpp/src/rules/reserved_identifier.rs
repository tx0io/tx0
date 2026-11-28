use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    ARRAY_DECLARATOR, CLASS_SPEC, DEFINE_DIRECTIVE, ENUM_SPEC, ENUMERATOR, FUNCTION_DECLARATOR,
    INIT_DECLARATOR, NAME, NAMESPACE_DEF, PARAM, POINTER_DECLARATOR, REFERENCE_DECLARATOR,
};
use tx0_rule::{Context, Rule};

use super::info;

/// Names that contain `__` or start with `_` and a capital letter are reserved for the
/// compiler and the standard library in every scope; one's own declarations or macros with
/// such names, include guards among them, may clash with theirs.
pub(crate) struct ReservedIdentifier(RuleInfo);

impl ReservedIdentifier {
    pub(crate) fn new() -> Self {
        Self(info(
            "reserved-identifier",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "a declared name or macro starts with two underscores or an underscore and a capital letter, which the implementation reserves",
        ))
    }
}

impl Default for ReservedIdentifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReservedIdentifier {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("__") && !cx.text().contains('_') {
            return;
        }
        let reserved = |text: &[u8]| {
            text.starts_with(b"__")
                || (text.len() > 1 && text[0] == b'_' && text[1].is_ascii_uppercase())
                || text.windows(2).any(|w| w == b"__")
        };
        let declaring = [
            CLASS_SPEC,
            DEFINE_DIRECTIVE,
            ENUM_SPEC,
            ENUMERATOR,
            FUNCTION_DECLARATOR,
            INIT_DECLARATOR,
            NAMESPACE_DEF,
            PARAM,
            POINTER_DECLARATOR,
            REFERENCE_DECLARATOR,
            ARRAY_DECLARATOR,
        ];
        for name in cx.nodes_of(NAME) {
            if !reserved(name.text()) || name.parent().is_none_or(|p| !declaring.contains(&p.kind())) {
                continue;
            }
            let written = String::from_utf8_lossy(name.text());
            cx.report(name, format!("`{written}` is a reserved name"))
                .note("rename it without a leading underscore and capital, or a double underscore")
                .emit();
        }
    }
}
