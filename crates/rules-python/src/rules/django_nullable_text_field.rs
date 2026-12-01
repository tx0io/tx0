use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, LITERAL, TRUE_KW};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::keyword;

use super::info;

/// A `CharField` or `TextField` with `null=True` can hold both `NULL` and the empty string
/// for "no value", and queries have to test for both. Django's convention is to store the
/// empty string and leave `null` off. Fields with `unique=True`, where several empty strings
/// would clash, are left alone.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct DjangoNullableTextField(RuleInfo);

impl DjangoNullableTextField {
    pub(crate) fn new() -> Self {
        Self(info(
            "django-nullable-text-field",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "a Django text field allows `NULL`, so an empty value can be stored in two ways",
        ))
    }
}

impl Default for DjangoNullableTextField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DjangoNullableTextField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        if !crate::api::imports_package(cx, "django") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child() else { continue };
            let text = callee.text();
            let last = text.rsplit(|&b| b == b'.').next().unwrap_or(text);
            if !matches!(last, b"CharField" | b"TextField" | b"SlugField" | b"EmailField" | b"URLField") {
                continue;
            }
            let is_true = |v: tx0_syntax::SyntaxNode<'_>| {
                v.kind() == LITERAL && v.first_token().is_some_and(|t| t.kind() == TRUE_KW)
            };
            let Some(null) = keyword(call, b"null").filter(|v| is_true(*v)) else { continue };
            if keyword(call, b"unique").is_some_and(is_true) {
                continue;
            }
            let field = String::from_utf8_lossy(last).into_owned();
            cx.report(
                null,
                format!("this `{field}` can store both `NULL` and the empty string for no value"),
            )
            .emit();
        }
    }
}
