use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{arguments, builtin_callee};
use crate::scope::Scopes;

use super::info;

/// `render(request, "page.html", locals())` hands every local variable to the template,
/// including ones that were never meant to be shown, and makes it impossible to see from the
/// view what the template uses. A dict that names the values does both.
pub(crate) struct DjangoLocalsContext(RuleInfo);

impl DjangoLocalsContext {
    pub(crate) fn new() -> Self {
        Self(info(
            "django-locals-context",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-200"],
            "`locals()` is passed as the context of a Django template",
        ))
    }
}

impl Default for DjangoLocalsContext {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DjangoLocalsContext {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::api::imports_package(cx, "django") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child() else { continue };
            let text = callee.text();
            if !(text.ends_with(b"render")
                || text.ends_with(b"render_to_response")
                || text.ends_with(b"render_to_string"))
            {
                continue;
            }
            for arg in arguments(call) {
                let value = arg
                    .children()
                    .last()
                    .filter(|_| arg.kind() == tx0_python::kind::KEYWORD_ARG)
                    .unwrap_or(arg);
                if value.kind() != CALL_EXPR {
                    continue;
                }
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if builtin_callee(scopes, value) == Some("locals") {
                    cx.report(value, "`locals()` gives the template every local variable").emit();
                }
            }
        }
    }
}
