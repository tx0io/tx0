use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR};

use super::{calls, info};

/// Upload middleware stores what clients send, on disk or in memory. Without a size limit
/// a client can fill the disk or the memory of the server with one request.
///
/// Reported are `multer(...)` calls without `limits`, and `formidable(...)` and
/// `new IncomingForm(...)` without `maxFileSize`, in files that use these libraries.
pub(crate) struct UploadWithoutSizeLimit(RuleInfo);

impl UploadWithoutSizeLimit {
    pub(crate) fn new() -> Self {
        Self(info(
            "upload-without-size-limit",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "a file upload handler is created without a limit on the size of files",
        ))
    }
}

impl Default for UploadWithoutSizeLimit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UploadWithoutSizeLimit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("multer") && !text.contains("formidable") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(NEW_EXPR)) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let key = match target.text() {
                b"multer" => "limits",
                b"formidable" | b"IncomingForm" | b"formidable.IncomingForm" => "maxFileSize",
                _ => continue,
            };
            let args = calls::args(call);
            let options = args.first().copied();
            if options.is_some_and(|o| o.kind() != tx0_ts::kind::OBJECT_EXPR) {
                continue;
            }
            if options.is_some_and(|o| o.children().any(|c| c.kind() == tx0_ts::kind::SPREAD_ELEMENT)) {
                continue;
            }
            if options.and_then(|o| calls::property(o, key)).is_none() {
                cx.report(call, "this upload handler has no limit on file size").emit();
            }
        }
    }
}
