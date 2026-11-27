use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{UsedWords, imports, remove_line};

/// An import whose name the file never uses adds a dependency the code does not have, and
/// leaves readers looking for where it is needed.
///
/// A single-type or single-static import counts as used when its simple name appears as an
/// identifier anywhere outside the imports, or as a word in a documentation comment, where
/// links such as `{@link Foo}` refer to it. Imports on demand (`.*`) are left alone. The
/// fix removes the import.
pub(crate) struct UnusedImport(RuleInfo);

impl UnusedImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-import",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "an imported name is not used in the file",
        ))
    }
}

impl Default for UnusedImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let decls = imports(cx);
        if decls.is_empty() {
            return;
        }
        let used = UsedWords::of(cx);
        let text = cx.tree().text();
        let mut found = Vec::new();
        for decl in decls {
            if decl.on_demand {
                continue;
            }
            let simple = decl.path.rsplit('.').next().unwrap_or(&decl.path);
            if !used.contains(text, simple.as_bytes()) {
                found.push((decl.node, decl.path.clone()));
            }
        }
        for (node, path) in found {
            let edit = remove_line(cx.text(), node);
            cx.report(node, format!("`{path}` is imported but not used"))
                .fix(Applicability::Safe, "remove the import", vec![edit])
                .emit();
        }
    }
}
