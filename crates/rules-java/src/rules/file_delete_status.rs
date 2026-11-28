use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::NEW_EXPR;

use super::support::calls_named;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `File.delete()` returns `false` when it fails, whether the file was missing, locked or
/// not permitted, and the reason is lost. `Files.delete(path)` throws an exception that
/// names the cause.
///
/// Reported is `delete()` on a variable declared as `File` or on `new File(...)`.
pub(crate) struct FileDeleteStatus(RuleInfo);

impl FileDeleteStatus {
    pub(crate) fn new() -> Self {
        Self(info(
            "file-delete-status",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a file is deleted with `File.delete`, which reports failure only as `false`, where `Files.delete` says why",
        ))
    }
}

impl Default for FileDeleteStatus {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FileDeleteStatus {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["delete"]) {
            if call.arg_count() != 0 {
                continue;
            }
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            let file = if receiver.kind() == NEW_EXPR {
                receiver.child(tx0_java::kind::CLASS_TYPE).and_then(crate::decl::simple_name) == Some(b"File")
            } else {
                scopes.variable_of(receiver).and_then(|v| v.ty).and_then(crate::decl::simple_name)
                    == Some(b"File")
            };
            if file && scopes.type_is(b"File", "java.io.File") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "`Files.delete` would say why deleting fails").emit();
        }
    }
}
