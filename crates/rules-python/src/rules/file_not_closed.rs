use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::ATTRIBUTE_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::calls_named;

/// `open(path).read()`: the file object is never closed by the
/// code, only when the garbage collector gets to it, which on interpreters other than
/// `CPython` can be much later. Until then the descriptor stays open, writes may not be
/// flushed, and Python warns with `ResourceWarning`. `with open(path) as f:` closes it,
/// as do `Path.read_text` and `Path.write_text`.
///
/// Reported are files opened with the builtin `open` with a method called on the result
/// right away, so that nothing can close it. A file passed to a call is left alone, since
/// the callee may take it over and close it.
pub(crate) struct FileNotClosed(RuleInfo);

impl FileNotClosed {
    pub(crate) fn new() -> Self {
        Self(info(
            "file-not-closed",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a file is opened and used in one expression, so nothing closes it",
        ))
    }
}

impl Default for FileNotClosed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FileNotClosed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["open"]) {
            let Some(parent) = call.parent() else { continue };
            let how = match parent.kind() {
                k if k == ATTRIBUTE_EXPR
                    && parent.first_child() == Some(call)
                    && crate::api::last_name(parent) != Some(b"close") =>
                {
                    "a method is called on it at once"
                }
                _ => continue,
            };
            cx.report(call, format!("this file is never closed: {how}, and no name is left to close it"))
                .note("open it in a `with` statement")
                .emit();
        }
    }
}
