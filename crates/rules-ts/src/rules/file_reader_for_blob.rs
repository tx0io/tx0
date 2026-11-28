use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::NEW_EXPR;

use super::info;

/// `Blob` and `File` have `text()`, `arrayBuffer()` and `stream()`, which return promises.
/// A `FileReader` needs an instance, an event handler and error handling for the same
/// result.
///
/// Reported are `new FileReader()` expressions.
pub(crate) struct FileReaderForBlob(RuleInfo);

impl FileReaderForBlob {
    pub(crate) fn new() -> Self {
        Self(info(
            "file-reader-for-blob",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `FileReader` reads a blob through events where `blob.text()` or `arrayBuffer()` returns a promise",
        ))
    }
}

impl Default for FileReaderForBlob {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FileReaderForBlob {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("FileReader") {
            return;
        }
        for expr in cx.nodes_of(NEW_EXPR) {
            if crate::syntax::callee(expr).is_some_and(|c| c.text() == b"FileReader") {
                cx.report(expr, "`blob.text()` or `blob.arrayBuffer()` read the blob without a `FileReader`")
                    .emit();
            }
        }
    }
}
