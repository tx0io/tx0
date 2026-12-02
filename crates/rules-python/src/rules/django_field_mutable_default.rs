use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, DICT_EXPR, LIST_EXPR, SET_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::{Args, callee, callee_last};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `data = models.JSONField(default={})` gives every new row the same dict object: a change
/// to the field of one unsaved instance shows up in all the others created in the same
/// process. Django's system check warns about it too (`fields.E010`). A callable, as in
/// `default=dict` or `default=list`, makes a fresh value for each instance.
///
/// Reported is a list, dict or set display given as `default=` to a field class of Django,
/// a callee whose dotted name starts with `django.` and whose last part ends with `Field`,
/// such as `models.JSONField`, `ArrayField` or `HStoreField`.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct DjangoFieldMutableDefault(RuleInfo);

impl DjangoFieldMutableDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "django-field-mutable-default",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a Django model field has a list, dict or set as its default, which every instance shares",
        ))
    }
}

impl Default for DjangoFieldMutableDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DjangoFieldMutableDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["default="])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if callee_last(call).is_none_or(|n| !n.ends_with(b"Field")) {
                continue;
            }
            let Some(default) = Args::of(call).and_then(|a| a.keyword("default")).map(unparen) else {
                continue;
            };
            let replacement = match default.kind() {
                k if k == LIST_EXPR => "list",
                k if k == DICT_EXPR => "dict",
                k if k == SET_EXPR => "set",
                _ => continue,
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !callee(scopes, call).is_some_and(|q| q.starts_with("django.")) {
                continue;
            }
            cx.report(default, "every instance of the model shares this one object as its default")
                .note(format!(
                    "pass a callable, such as `default={replacement}`, to make a new value for each instance"
                ))
                .emit();
        }
    }
}
