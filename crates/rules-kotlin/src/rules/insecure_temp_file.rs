use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `createTempFile()` and `createTempDir()` of `kotlin.io` are deprecated because the file
/// they create may be readable by other users of the system. `kotlin.io.path.createTempFile`
/// and `createTempDirectory` use restrictive permissions.
pub(crate) struct InsecureTempFile(RuleInfo);

impl InsecureTempFile {
    pub(crate) fn new() -> Self {
        Self(info(
            "insecure-temp-file",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-377"],
            "a temporary file or directory is created with `kotlin.io`'s `createTempFile` or `createTempDir`, which use default permissions",
        ))
    }
}

impl Default for InsecureTempFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InsecureTempFile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let imports = Imports::of(cx);
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(name, "createTempFile" | "createTempDir") || call.callee.kind() != NAME_REF {
                continue;
            }
            if !imports.may_refer(name, &format!("kotlin.io.{name}")) {
                continue;
            }
            cx.report(call.callee, format!("`{name}` of `kotlin.io` may create a file other users can read"))
                .note("use `kotlin.io.path.createTempFile` or `createTempDirectory`")
                .emit();
        }
    }
}
