use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, DEL_STMT, SUBSCRIPT_EXPR};
use tx0_rule::{Context, Rule};

use super::info;

/// `request.headers["X-Token"]` raises when the header is missing, and Flask answers with a
/// bare 400 while Django's `request.META[...]` gives a 500. Headers are under the client's
/// control; `.get()` with a default handles the missing case on purpose.
pub(crate) struct RequestHeaderSubscript(RuleInfo);

impl RequestHeaderSubscript {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-header-subscript",
            Tier::Strict,
            Level::Note,
            &["bug"],
            "a request header is read with `[...]`, which fails the request when the client did not send it",
        ))
    }
}

impl Default for RequestHeaderSubscript {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RequestHeaderSubscript {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("request.") {
            return;
        }
        for subscript in cx.nodes_of(SUBSCRIPT_EXPR) {
            let Some(base) = subscript.first_child() else { continue };
            if !matches!(
                base.text(),
                b"request.headers" | b"request.META" | b"self.request.headers" | b"self.request.META"
            ) {
                continue;
            }
            let written = subscript.parent().is_some_and(|p| {
                (p.kind() == ASSIGN_STMT && p.children().last() != Some(subscript)) || p.kind() == DEL_STMT
            });
            if !written {
                cx.report(subscript, "a missing header makes this lookup fail; `.get()` handles it").emit();
            }
        }
    }
}
