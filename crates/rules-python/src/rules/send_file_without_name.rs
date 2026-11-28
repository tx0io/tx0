use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{Args, callee_last, calls_named};
use crate::syntax::unparen;

use super::info;

/// For a path, `send_file` guesses the type from the file name; a `BytesIO` or open file object
/// has none, and Flask raises or sends a generic type. `mimetype=` or `download_name=` gives it
/// what to go by.
pub(crate) struct SendFileWithoutName(RuleInfo);

impl SendFileWithoutName {
    pub(crate) fn new() -> Self {
        Self(info(
            "send-file-without-name",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "Flask's `send_file` is given an in-memory file without `mimetype` or `download_name`, so it cannot tell the content type",
        ))
    }
}

impl Default for SendFileWithoutName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SendFileWithoutName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("send_file") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["flask.send_file"]) {
            let Some(args) = Args::of(call) else { continue };
            let Some(file) = args.get(0, "path_or_file").map(unparen) else { continue };
            let in_memory =
                file.kind() == CALL_EXPR && matches!(callee_last(file), Some(b"BytesIO" | b"StringIO"));
            let named = ["mimetype", "download_name", "attachment_filename"]
                .iter()
                .any(|k| args.keyword(k).is_some());
            if in_memory && !named && !args.unpacked {
                cx.report(call, "an in-memory file has no name to take the content type from").emit();
            }
        }
    }
}
