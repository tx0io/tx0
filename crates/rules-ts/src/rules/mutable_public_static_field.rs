use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{
    CLASS_BODY, PRIVATE_KW, PRIVATE_NAME, PROPERTY_DECL, PROTECTED_KW, READONLY_KW, STATIC_KW,
};

use super::info;

/// A public static field is global state reachable from everywhere the class is. Unless it
/// is `readonly`, any module can change it and every other one sees the change, which
/// makes behaviour depend on the order modules run.
///
/// Reported are static fields of classes that are neither `private`, `protected`, `#private`
/// nor `readonly`, in TypeScript.
pub(crate) struct MutablePublicStaticField(RuleInfo);

impl MutablePublicStaticField {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutable-public-static-field",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class has a public static field that is not `readonly`, which any code can change for every user of the class",
        ))
    }
}

impl Default for MutablePublicStaticField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutablePublicStaticField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path();
        if [".js", ".jsx", ".mjs", ".cjs"].iter().any(|e| path.ends_with(e)) || !cx.text().contains("static")
        {
            return;
        }
        for field in cx.nodes_of(PROPERTY_DECL) {
            if field.parent().is_none_or(|p| p.kind() != CLASS_BODY) || field.child_token(STATIC_KW).is_none()
            {
                continue;
            }
            if [PRIVATE_KW, PROTECTED_KW, READONLY_KW, PRIVATE_NAME]
                .iter()
                .any(|k| field.child_token(*k).is_some())
            {
                continue;
            }
            if field.child_token(tx0_ts::kind::DECLARE_KW).is_some()
                || field.children().any(|c| c.kind() == tx0_ts::kind::DECORATOR)
            {
                continue;
            }
            let Some(name) = crate::syntax::member_name_token(field) else { continue };
            cx.report_span(
                crate::syntax::token_span(name),
                crate::symbol(field),
                format!("`{}` is a static field that any code can change", crate::syntax::token_str(name)),
            )
            .emit();
        }
    }
}
