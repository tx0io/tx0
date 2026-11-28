use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, STRING_LIT};
use tx0_rule::{Context, Rule};

use crate::api::{imports_from, keyword, method_call};
use crate::syntax::unparen;

use super::info;

/// The `httpx`-based `TestClient` takes form fields in `data=` and a raw body in `content=`;
/// raw bytes or text in `data=` still work but warn and are on their way out.
pub(crate) struct TestclientDataForBody(RuleInfo);

impl TestclientDataForBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "testclient-data-for-body",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a Starlette or FastAPI test client sends raw bytes or text with `data=`, which is deprecated in favour of `content=`",
        ))
    }
}

impl Default for TestclientDataForBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestclientDataForBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("data=") || !(imports_from(cx, "fastapi") || imports_from(cx, "starlette")) {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, method)) = method_call(call) else { continue };
            if !matches!(method, b"post" | b"put" | b"patch" | b"delete" | b"request") {
                continue;
            }
            if let Some(data) = keyword(call, b"data").map(unparen).filter(|d| d.kind() == STRING_LIT) {
                cx.report(data, "raw bytes or text go in `content=`; `data=` is for form fields").emit();
            }
        }
    }
}
