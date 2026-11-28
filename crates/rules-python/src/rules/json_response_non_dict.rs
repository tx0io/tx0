use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{LIST_COMP, LIST_EXPR, TUPLE_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};
use crate::syntax::unparen;

use super::info;

/// `JsonResponse` accepts only a dict unless `safe=False` is passed, a guard from the time when
/// top-level JSON arrays were a security risk. A list, tuple or comprehension as the data
/// makes every request to the view fail.
pub(crate) struct JsonResponseNonDict(RuleInfo);

impl JsonResponseNonDict {
    pub(crate) fn new() -> Self {
        Self(info(
            "json-response-non-dict",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "Django's `JsonResponse` is given a list or tuple without `safe=False`, which raises `TypeError`",
        ))
    }
}

impl Default for JsonResponseNonDict {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JsonResponseNonDict {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("JsonResponse") {
            return;
        }
        let mut scopes = None;
        for (call, _) in
            calls_named(cx, &mut scopes, &["django.http.JsonResponse", "django.http.response.JsonResponse"])
        {
            let Some(args) = Args::of(call) else { continue };
            let Some(data) = args.get(0, "data").map(unparen) else { continue };
            if [LIST_EXPR, LIST_COMP, TUPLE_EXPR].contains(&data.kind())
                && args.keyword("safe").is_none()
                && !args.unpacked
            {
                cx.report(
                    data,
                    "`JsonResponse` refuses data that is not a dict unless `safe=False` is given",
                )
                .emit();
            }
        }
    }
}
