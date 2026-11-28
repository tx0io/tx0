use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, ATTRIBUTE, NAMED_TYPE};
use tx0_rule::{Context, Rule};

use crate::syntax::{is_null, operation};

use super::info;

/// Without a size limit, a single request can stream gigabytes into memory or onto disk and
/// exhaust the server. `[DisableRequestSizeLimit]`, `MaxRequestBodySize = null` and limits
/// of `long.MaxValue` or `int.MaxValue` remove it; a generous but finite limit on the
/// endpoints that need large uploads keeps the protection elsewhere.
pub(crate) struct RequestSizeUnlimited(RuleInfo);

impl RequestSizeUnlimited {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-size-unlimited",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-770"],
            "the limit on the size of request bodies is removed",
        ))
    }
}

impl Default for RequestSizeUnlimited {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RequestSizeUnlimited {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Limit", "BodySize", "BufferSize"]) {
            return;
        }
        for attr in cx.nodes_of(ATTRIBUTE) {
            if attr.child(NAMED_TYPE).is_some_and(|n| n.text().ends_with(b"DisableRequestSizeLimit")) {
                cx.report(attr, "the request size limit is removed").emit();
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            let target = op.left.text();
            let limit = target.ends_with(b"MaxRequestBodySize")
                || target.ends_with(b"MultipartBodyLengthLimit")
                || target.ends_with(b"MaxRequestBodyBufferSize");
            if op.operator == "=" && limit && (is_null(op.right) || op.right.text().ends_with(b".MaxValue")) {
                cx.report(assign, "the request size limit is removed").emit();
            }
        }
    }
}
