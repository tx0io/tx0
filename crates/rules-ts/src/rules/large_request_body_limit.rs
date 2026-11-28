use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// Body parsers read the whole request into memory. A large `limit` lets a client tie up
/// memory and CPU with a few big requests. Endpoints that take large uploads are better
/// served by streaming.
///
/// Reported are `json`, `urlencoded`, `raw` and `text` parsers of Express or `body-parser`
/// with a `limit` above 10 MB, and `multer` with a `fileSize` limit above 10 MB.
pub(crate) struct LargeRequestBodyLimit(RuleInfo);

impl LargeRequestBodyLimit {
    pub(crate) fn new() -> Self {
        Self(info(
            "large-request-body-limit",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "a body parser accepts request bodies larger than 10 MB, which lets clients exhaust memory",
        ))
    }
}

impl Default for LargeRequestBodyLimit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LargeRequestBodyLimit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("limit") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let limit = match target.text() {
                b"express.json"
                | b"express.urlencoded"
                | b"express.raw"
                | b"express.text"
                | b"bodyParser.json"
                | b"bodyParser.urlencoded"
                | b"bodyParser.raw"
                | b"bodyParser.text" => calls::args(call).first().and_then(|a| calls::property(*a, "limit")),
                b"multer" => calls::args(call)
                    .first()
                    .and_then(|a| calls::property(*a, "limits"))
                    .and_then(|l| calls::property(l, "fileSize")),
                _ => continue,
            };
            let Some(limit) = limit else { continue };
            let bytes = match constant(limit) {
                Some(Constant::Number(n)) => Some(n),
                Some(Constant::String(s)) => size(&s),
                _ => None,
            };
            if bytes.is_some_and(|b| b > 10.0 * 1024.0 * 1024.0) {
                cx.report(limit, "this accepts request bodies larger than 10 MB").emit();
            }
        }
    }
}

/// The bytes of a size such as `50mb` or `1gb`.
fn size(text: &str) -> Option<f64> {
    let lower = text.trim().to_ascii_lowercase();
    let digits: String = lower.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let unit = lower[digits.len()..].trim();
    let factor = match unit {
        "" | "b" => 1.0,
        "kb" => 1024.0,
        "mb" => 1024.0 * 1024.0,
        "gb" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    digits.parse::<f64>().ok().map(|n| n * factor)
}
