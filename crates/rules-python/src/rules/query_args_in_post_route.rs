use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, STRING_LIT};
use tx0_rule::{Context, Rule};

use crate::api::keyword;
use crate::defs::own_nodes;
use crate::syntax::string_value;
use crate::web::{Framework, routes};

use super::info;

/// Data sent with a form or JSON body arrives in `request.form` or `request.get_json()`;
/// `request.args` holds only the query string of the URL. A write endpoint that reads it
/// usually looks for the data in the wrong place, and values in URLs end up in logs.
pub(crate) struct QueryArgsInPostRoute(RuleInfo);

impl QueryArgsInPostRoute {
    pub(crate) fn new() -> Self {
        Self(info(
            "query-args-in-post-route",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a Flask route that accepts only POST, PUT or PATCH reads `request.args`, the query string, instead of the body",
        ))
    }
}

impl Default for QueryArgsInPostRoute {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for QueryArgsInPostRoute {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("request.args") {
            return;
        }
        for route in routes(cx) {
            if route.framework != Framework::Flask {
                continue;
            }
            let Some(methods) = keyword(route.call, b"methods") else { continue };
            let names: Vec<Vec<u8>> = methods
                .children()
                .filter(|m| m.kind() == STRING_LIT)
                .filter_map(|m| string_value(m).map(|v| v.value.to_ascii_uppercase()))
                .collect();
            let writes_only = !names.is_empty()
                && names.len() == methods.children().count()
                && names.iter().all(|n| matches!(n.as_slice(), b"POST" | b"PUT" | b"PATCH"));
            if !writes_only {
                continue;
            }
            let reads: Vec<_> = own_nodes(route.def)
                .filter(|n| n.kind() == ATTRIBUTE_EXPR && n.text() == b"request.args")
                .collect();
            for read in reads {
                cx.report(read, "this write-only route reads the query string; the data is in the body")
                    .emit();
            }
        }
    }
}
