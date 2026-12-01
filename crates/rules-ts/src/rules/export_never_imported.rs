use std::collections::HashSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::summary::{ExportKind, flag};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// A named export that no module of the project imports is code the module keeps public for
/// nobody: it can be made local, or removed if the module does not use it either.
///
/// The rule looks only at internal modules: files that other files of the project import by
/// relative path, and that no import may reach in a way it cannot follow. A module is left
/// alone when any file imports all of it (`import * as`, `export *`, `require`, `import()`),
/// when a package name or alias could name it, when it is an `index` file, a test, story,
/// mock or declaration file, or when its exports cannot be listed. Default exports are left
/// alone, since frameworks load them by convention. Imports in files the pack does not
/// read, such as Vue or Svelte components, are not seen, which is one reason the rule is in
/// the strict tier. A check of some files only, such as the changed ones, does not see the
/// imports of the others and reports nothing.
pub(crate) struct ExportNeverImported(RuleInfo);

impl ExportNeverImported {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "export-never-imported",
                Tier::Strict,
                Level::Warning,
                &["smell", "maintainability"],
                "a module exports a name that no other module of the project imports",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for ExportNeverImported {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExportNeverImported {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for ExportNeverImported {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        // A file outside a partial view may import any name.
        if !cx.sees_whole_project() {
            return;
        }
        let summary = cx.summary();
        let skipped = flag::INCOMPLETE | flag::OPEN_EXPORTS | flag::TEST_FILE | flag::DECLARATION_FILE;
        if summary.flags & skipped != 0 || summary.exports.is_empty() {
            return;
        }
        let path = cx.path();
        let file_name = path.rsplit('/').next().unwrap_or(path);
        if file_name.starts_with("index.") {
            return;
        }
        let own = cx.file();
        if cx.possibly_aliased(own) {
            return;
        }
        let importers = cx.importers(own);
        if importers.is_empty() {
            return;
        }
        let mut used: HashSet<&str> = HashSet::new();
        for (file, import) in &importers {
            let name = cx.str_of(*file, import.name);
            if name == "*" || import.flags & flag::AUGMENT != 0 {
                return;
            }
            used.insert(name);
        }
        for export in &summary.exports {
            let name = summary.str(export.name);
            let named = matches!(export.kind, ExportKind::Local | ExportKind::Reexport);
            if !named || name == "default" || name.is_empty() || used.contains(&name) {
                continue;
            }
            cx.report(
                export.anchor,
                format!("`{name}` is exported, but no module of the project imports it"),
            )
            .note("the export can be dropped, and the declaration too if the module does not use it")
            .emit();
        }
    }
}
