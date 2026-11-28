use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// The names in a zip or jar archive can contain `../`, so `File(target, entry.name)` may point
/// outside `target` and overwrite any file the program may write. The usual check compares the
/// canonical path of the result with the target directory. Reported when the function
/// creates such a file and calls none of `canonicalPath`, `normalize`, `startsWith` or
/// `contains("..")`.
pub(crate) struct ZipEntryTraversal(RuleInfo);

impl ZipEntryTraversal {
    pub(crate) fn new() -> Self {
        Self(info(
            "zip-entry-path-traversal",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-22"],
            "a file is created from the name of an archive entry without checking that it stays in the target directory",
        ))
    }
}

impl Default for ZipEntryTraversal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ZipEntryTraversal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            let Some(body) = function_body(decl) else { continue };
            let body_text = text(body);
            if !body_text.contains(".name") || !(body_text.contains("Entry") || body_text.contains("entry")) {
                continue;
            }
            if ["canonicalPath", "canonicalFile", "normalize", "startsWith", "\"..\"", "toRealPath"]
                .iter()
                .any(|guard| body_text.contains(guard))
            {
                continue;
            }
            for node in body.descendants() {
                let Some(call) = Call::of(node) else { continue };
                if !matches!(call.name(), Some("File" | "resolve")) {
                    continue;
                }
                let entry_name = call.args().into_iter().any(|a| {
                    let a = unparen(a);
                    a.kind() == DOT_EXPR
                        && a.last_token().is_some_and(|t| token_text(t) == "name")
                        && a.first_child().is_some_and(|r| text(r).to_ascii_lowercase().contains("entry"))
                });
                if !entry_name {
                    continue;
                }
                cx.report(node, "the entry name can contain `../` and lead outside the target directory")
                    .note("check that the canonical path of the file starts with the target directory")
                    .emit();
            }
        }
    }
}
