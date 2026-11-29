use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, ASSIGN_STMT, BLOCK, CLASS_DEF, IDENT, NAME, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};

use crate::syntax::string_value;

use super::info;

/// `fields = "__all__"` and `exclude = [...]` in the `Meta` of a `ModelForm` or
/// `ModelSerializer` accept every field of the model that is not excluded, including fields
/// added to the model later, such as an `is_admin` flag, which users can then set by
/// posting them. Listing the fields keeps the form to what it is meant to change.
pub(crate) struct DjangoFormAllFields(RuleInfo);

impl DjangoFormAllFields {
    pub(crate) fn new() -> Self {
        Self(info(
            "django-form-all-fields",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-915"],
            "a Django model form or serializer exposes every model field with `__all__` or `exclude`",
        ))
    }
}

impl Default for DjangoFormAllFields {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DjangoFormAllFields {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::api::imports_package(cx, "django") && !crate::api::imports_package(cx, "rest_framework") {
            return;
        }
        for class in cx.nodes_of(CLASS_DEF) {
            let model_form = class.child(ARG_LIST).is_some_and(|args| {
                args.children()
                    .any(|b| b.text().ends_with(b"ModelForm") || b.text().ends_with(b"ModelSerializer"))
            });
            if !model_form {
                continue;
            }
            let Some(body) = class.child(BLOCK) else { continue };
            let metas = body.children().filter(|c| {
                c.kind() == CLASS_DEF && c.child_token(IDENT).is_some_and(|t| t.text() == b"Meta")
            });
            for meta in metas {
                let Some(meta_body) = meta.child(BLOCK) else { continue };
                for stmt in meta_body.children().filter(|s| s.kind() == ASSIGN_STMT) {
                    let parts: Vec<_> = stmt.children().collect();
                    let [target, value] = parts.as_slice() else { continue };
                    if target.kind() != NAME {
                        continue;
                    }
                    let all = target.text() == b"fields"
                        && value.kind() == STRING_LIT
                        && string_value(*value).is_some_and(|v| v.value == b"__all__");
                    if all {
                        cx.report(*value, "`__all__` accepts every model field, also ones added later")
                            .emit();
                    } else if target.text() == b"exclude" {
                        cx.report(
                            *target,
                            "`exclude` accepts every model field not listed, also ones added later",
                        )
                        .emit();
                    }
                }
            }
        }
    }
}
