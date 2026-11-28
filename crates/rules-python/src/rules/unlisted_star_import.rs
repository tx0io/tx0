use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{IMPORT_FROM_STMT, STAR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// A star import binds every public name of the module, so a reader cannot see where a name
/// comes from, a later version of the module can shadow names of the file, and tools cannot
/// tell unused or undefined names apart. `__init__.py` files, which often gather the names of
/// their submodules this way, and stubs are not checked.
pub(crate) struct UnlistedStarImport(RuleInfo);

impl UnlistedStarImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "unlisted-star-import",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`from module import *` binds names that the file does not list",
        ))
    }
}

impl Default for UnlistedStarImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnlistedStarImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IMPORT_FROM_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let file = cx.path().rsplit('/').next().unwrap_or("");
        if file == "__init__.py" || crate::naming::is_stub(cx.path()) {
            return;
        }
        for stmt in cx.nodes_of(IMPORT_FROM_STMT) {
            if stmt.child_token(STAR).is_some() {
                let text = crate::syntax::one_line(cx, stmt);
                cx.report(stmt, format!("`{text}` binds names the file does not list")).emit();
            }
        }
    }
}
