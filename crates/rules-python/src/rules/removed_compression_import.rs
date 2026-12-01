use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{DOTTED_NAME, IDENT, IMPORT_ALIAS, IMPORT_FROM_STMT, IMPORT_STMT};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;

/// Python 3.14 gathers `zlib`, `gzip`, `bz2`, `lzma` and the new `zstd` under the `compression`
/// package and keeps the old names as aliases for compatibility. Code that targets 3.14 and
/// later can import `compression.zlib` and the others from their new home.
///
/// Reported only where the project requires Python 3.14 or later.
pub(crate) struct RemovedCompressionImport(RuleInfo);

impl RemovedCompressionImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "compression-module-location",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a compression module such as `zlib` or `lzma` is imported from its old top-level name, which Python 3.14 moved under `compression`",
        ))
    }
}

impl Default for RemovedCompressionImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RemovedCompressionImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PYTHON_PROJECT)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::version::at_least(cx, 14) {
            return;
        }
        let text = cx.text();
        if !["zlib", "gzip", "bz2", "lzma"].iter().any(|m| text.contains(m)) {
            return;
        }
        for stmt in cx.nodes_of(IMPORT_STMT) {
            for alias in stmt.children().filter(|a| a.kind() == IMPORT_ALIAS) {
                let Some(name) = alias.child(DOTTED_NAME) else { continue };
                if matches!(name.text(), b"zlib" | b"gzip" | b"bz2" | b"lzma") {
                    cx.report(
                        name,
                        format!(
                            "`{}` lives under `compression` since Python 3.14",
                            String::from_utf8_lossy(name.text())
                        ),
                    )
                    .emit();
                }
            }
        }
        for stmt in cx.nodes_of(IMPORT_FROM_STMT) {
            let Some(module) = stmt
                .child(DOTTED_NAME)
                .filter(|m| m.child_tokens().filter(|t| t.kind() == IDENT).count() == 1)
            else {
                continue;
            };
            if matches!(module.text(), b"zlib" | b"gzip" | b"bz2" | b"lzma") {
                cx.report(
                    module,
                    format!(
                        "`{}` lives under `compression` since Python 3.14",
                        String::from_utf8_lossy(module.text())
                    ),
                )
                .emit();
            }
        }
    }
}
