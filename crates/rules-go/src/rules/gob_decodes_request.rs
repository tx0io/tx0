use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::request::{RequestValues, Web};
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `gob.NewDecoder(r.Body).Decode(&msg)`: the documentation of `encoding/gob` says that
/// the package is not hardened against adversarial input and checks sizes only roughly, so
/// a crafted stream from a client can make the decoder allocate far more memory than the
/// request is long, or spend long on it. Data from clients is decoded with a format meant
/// for it, such as JSON with a limited body, and gob kept for trusted peers.
///
/// Reported is a call of `gob.NewDecoder` whose reader is the body of a request, as
/// `r.Body` of an `*http.Request` parameter or `c.Request.Body` of a gin context, or holds
/// a request value, such as `bytes.NewReader(c.Body())` in fiber.
pub(crate) struct GobDecodesRequest(RuleInfo);

impl GobDecodesRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "gob-decodes-request",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-502"],
            "the body of an HTTP request is decoded with `encoding/gob`, which is not built for untrusted input",
        ))
    }
}

impl Default for GobDecodesRequest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GobDecodesRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"encoding/gob")
            || (!scope::imports(tree, b"net/http") && !Web::of(tree).any())
        {
            return;
        }
        let scopes = Scopes::of(cx);
        let values = RequestValues::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"encoding/gob", b"NewDecoder")) {
                continue;
            }
            let [reader] = arguments(call)[..] else { continue };
            if values.body(&scopes, reader) || reads_request(&values, &scopes, reader) {
                cx.report(call, "a gob decoder reads data sent by the client")
                    .note("decode client data with a format meant for it, and keep gob for trusted peers")
                    .emit();
            }
        }
    }
}

/// Whether a reader is made from a request value, as `bytes.NewReader(c.Body())`.
fn reads_request(values: &RequestValues, scopes: &Scopes<'_>, reader: tx0_syntax::SyntaxNode<'_>) -> bool {
    if values.holds(scopes, reader) {
        return true;
    }
    matches!(
        called(scopes, reader),
        Some((b"bytes" | b"strings", b"NewReader" | b"NewBufferString" | b"NewBuffer"))
    ) && arguments(reader).first().is_some_and(|a| values.holds(scopes, *a) || values.body(scopes, *a))
}
