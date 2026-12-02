use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, BLOCK, CLASS_DEF, FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use crate::metrics::name_span;

use super::info;

/// Django shows model instances by their `__str__` in the admin, in form choices and in the
/// shell; without one they read as `Book object (17)`. Checked are classes whose base is
/// `models.Model` or `Model`, unless their `Meta` makes them abstract.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct DjangoModelWithoutStr(RuleInfo);

impl DjangoModelWithoutStr {
    pub(crate) fn new() -> Self {
        Self(info(
            "django-model-without-str",
            Tier::All,
            Level::Note,
            &["style"],
            "a Django model defines no `__str__`, so the admin and shell show it as `Model object (1)`",
        ))
    }
}

impl Default for DjangoModelWithoutStr {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DjangoModelWithoutStr {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        if !crate::api::imports_package(cx, "django") {
            return;
        }
        for class in cx.nodes_of(CLASS_DEF) {
            let model = class
                .child(ARG_LIST)
                .is_some_and(|args| args.children().any(|b| matches!(b.text(), b"models.Model" | b"Model")));
            let Some(body) = class.child(BLOCK) else { continue };
            if !model {
                continue;
            }
            let has_str = body.children().any(|c| {
                c.kind() == FUNCTION_DEF && c.child_token(IDENT).is_some_and(|t| t.text() == b"__str__")
            });
            let abstract_meta = body.children().any(|c| {
                c.kind() == CLASS_DEF && c.child_token(IDENT).is_some_and(|t| t.text() == b"Meta") && {
                    let text = c.text();
                    text.windows(8).any(|w| w == b"abstract")
                }
            });
            if has_str || abstract_meta {
                continue;
            }
            let span = name_span(class);
            cx.report_span(
                span,
                crate::symbol(class),
                "this model has no `__str__`, so Django shows it as `Model object`",
            )
            .emit();
        }
    }
}
