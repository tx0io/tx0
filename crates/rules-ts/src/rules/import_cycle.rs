use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// Modules that import each other, directly or through others, are evaluated in an order
/// that depends on which one is loaded first: a module can see the bindings of another
/// before they are initialized, and the modules can only be understood, tested and split
/// together.
///
/// The edges are the imports that are evaluated with a module: static imports and
/// re-exports of project files, but not `import type`, `import()` or `require`. Each module
/// of a cycle gets one finding, at its first import that leads back to it, with the
/// shortest chain of imports that closes the cycle.
pub(crate) struct ImportCycle(RuleInfo);

impl ImportCycle {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "import-cycle",
                Tier::Strict,
                Level::Warning,
                &["smell", "maintainability"],
                "a module imports, directly or through other modules, a module that imports it",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for ImportCycle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImportCycle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for ImportCycle {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let Some(cycle) = cx.cycle() else { return };
        let summary = cx.summary();
        for (import, target) in cx.import_edges() {
            if cycle.binary_search(&target).is_err() {
                continue;
            }
            let Some(chain) = cx.import_path_back(target) else { continue };
            let here = cx.path();
            let dir = here.rsplit_once('/').map_or("", |(d, _)| d);
            let names: Vec<String> = std::iter::once(here)
                .chain(chain.iter().map(|&f| cx.path_of(f)))
                .map(|p| relative(dir, p))
                .collect();
            let anchor = summary.imports[import as usize].anchor;
            cx.report(anchor, format!("this import closes a cycle: {}", names.join(" -> ")))
                .note(format!("{} modules of the project import each other in a cycle", cycle.len()))
                .emit();
            return;
        }
    }
}

/// A path as seen from the directory `dir`, for messages.
fn relative(dir: &str, path: &str) -> String {
    if dir.is_empty() {
        return path.to_owned();
    }
    path.strip_prefix(dir)
        .and_then(|p| p.strip_prefix('/'))
        .map_or_else(|| path.to_owned(), |p| format!("./{p}"))
}
