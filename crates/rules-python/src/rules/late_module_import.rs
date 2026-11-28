use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ANN_ASSIGN_STMT, ASSIGN_STMT, EXPR_STMT, IF_STMT, IMPORT_FROM_STMT, IMPORT_STMT, STRING_LIT, TRY_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// PEP 8 places imports at the top of a module, after its docstring and before other code,
/// so that the dependencies of a module can be seen at once. Reported are imports directly at
/// module level that follow a statement other than an import, the docstring, `__future__`
/// imports, assignments to dunder names such as `__all__`, and calls that commonly set up
/// imports, such as `sys.path` changes and `warnings` filters. Imports inside `if`, `try`
/// and functions are not affected.
pub(crate) struct LateModuleImport(RuleInfo);

impl LateModuleImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "late-module-import",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a module-level import comes after other code",
        ))
    }
}

impl Default for LateModuleImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LateModuleImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut code_seen = false;
        for stmt in cx.tree().root().children() {
            let kind = stmt.kind();
            if kind == IMPORT_STMT || kind == IMPORT_FROM_STMT {
                if code_seen {
                    cx.report(stmt, "this import comes after other code").emit();
                }
                continue;
            }
            if !allowed_before_imports(stmt) {
                code_seen = true;
            }
        }
    }
}

/// Statements that may come before imports: docstrings and other strings, dunder
/// assignments, set-up calls on `sys`, `os` and `warnings`, and `if`/`try` blocks, which
/// often import conditionally.
fn allowed_before_imports(stmt: SyntaxNode<'_>) -> bool {
    let kind = stmt.kind();
    if kind == IF_STMT || kind == TRY_STMT {
        return true;
    }
    if kind == EXPR_STMT {
        let Some(expr) = stmt.first_child() else { return true };
        let text = expr.text();
        return expr.kind() == STRING_LIT
            || text.starts_with(b"sys.")
            || text.starts_with(b"os.")
            || text.starts_with(b"warnings.")
            || text.starts_with(b"site.")
            || text.starts_with(b"matplotlib.use")
            || text.starts_with(b"pytest.importorskip");
    }
    if kind == ASSIGN_STMT || kind == ANN_ASSIGN_STMT {
        return stmt
            .first_child()
            .is_some_and(|t| t.text().starts_with(b"__") || t.text().starts_with(b"sys."));
    }
    false
}
