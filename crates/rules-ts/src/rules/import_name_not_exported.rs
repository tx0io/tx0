use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::summary::flag;
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// An import of a name that the imported module does not export fails: TypeScript does not
/// compile it, an ES module fails to link, and a bundler leaves the binding `undefined`.
/// It follows renames and removals in another file that were not carried over.
///
/// Only relative imports of files of the project are checked, and only against modules
/// whose exports can be listed: modules that use `module.exports`, `export =`, Flow, have
/// syntax errors, pass on the exports of a package, or that another file augments with
/// `declare module`, are left alone, and so are declaration files, which export what they
/// declare without saying so. A script without any export is taken to be a `CommonJS`
/// module, and the types a script declares with `@typedef` or `@callback` count as its
/// exports. When a specifier may mean a source and its compiled output, the name must be
/// missing from both.
pub(crate) struct ImportNameNotExported(RuleInfo);

impl ImportNameNotExported {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "import-name-not-exported",
                Tier::Recommended,
                Level::Error,
                &["bug"],
                "an import names a binding that the imported module of the project does not export",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for ImportNameNotExported {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImportNameNotExported {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for ImportNameNotExported {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        if summary.has(flag::INCOMPLETE) {
            return;
        }
        for (i, import) in (0u32..).zip(&summary.imports) {
            let name = summary.str(import.name);
            if name.is_empty()
                || name == "*"
                || import.flags & (flag::DYNAMIC | flag::REQUIRE | flag::AUGMENT) != 0
            {
                continue;
            }
            let targets = cx.import_targets(i);
            if targets.is_empty() {
                continue;
            }
            let found = targets.iter().any(|&t| {
                let set = cx.exports(t);
                set.open || set.has(name)
            });
            if found {
                continue;
            }
            let spec = summary.str(import.module);
            let message = if name == "default" {
                format!("`{spec}` has no default export")
            } else {
                format!("`{spec}` does not export `{name}`")
            };
            cx.report(import.anchor, message)
                .note("the binding is missing at run time, or the file does not compile")
                .emit();
        }
    }
}
