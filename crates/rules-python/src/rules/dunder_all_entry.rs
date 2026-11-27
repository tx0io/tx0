use std::collections::BTreeSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASSIGN_STMT, AUG_ASSIGN_STMT, CALL_EXPR, FUNCTION_DEF, IMPORT_FROM_STMT, LIST_EXPR, MODULE, NAME, STAR,
    TUPLE_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{ScopeKind, Scopes};
use crate::syntax::{one_line, string_value, unparen};

/// `__all__ = ["load", "dump", Loader]`: `__all__` lists the names that `from module
/// import *` copies, as strings. An entry that is not a string makes the star import
/// raise `TypeError`, and a name the module does not define makes it raise
/// `AttributeError`, often in a user's code rather than in the module's own tests.
///
/// Names are looked up among the module's own bindings. A module with a star import, a
/// module-level `__getattr__`, or a call of `globals()` can define names this check does
/// not see, so only non-string entries are reported there. So is a package's
/// `__init__.py`, whose `__all__` may list submodules, which a star import loads.
pub(crate) struct DunderAllEntry(RuleInfo);

impl DunderAllEntry {
    pub(crate) fn new() -> Self {
        Self(info(
            "dunder-all-entry",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an entry of `__all__` is not a string, or names nothing the module defines",
        ))
    }
}

impl Default for DunderAllEntry {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DunderAllEntry {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut lists: Vec<SyntaxNode<'_>> = Vec::new();
        for kind in [ASSIGN_STMT, AUG_ASSIGN_STMT] {
            for stmt in cx.nodes_of(kind) {
                if stmt.parent().is_none_or(|p| p.kind() != MODULE) {
                    continue;
                }
                let parts: Vec<SyntaxNode<'_>> = stmt.children().collect();
                let [target, value] = parts.as_slice() else { continue };
                if target.kind() != NAME || target.text() != b"__all__" {
                    continue;
                }
                let value = unparen(*value);
                if value.kind() == LIST_EXPR || value.kind() == TUPLE_EXPR {
                    lists.push(value);
                }
            }
        }
        if lists.is_empty() {
            return;
        }
        let open_ended = cx.path().ends_with("__init__.py")
            || cx.path().ends_with("__init__.pyi")
            || cx.nodes_of(IMPORT_FROM_STMT).any(|s| s.child_token(STAR).is_some())
            || cx.nodes_of(FUNCTION_DEF).any(|d| {
                d.parent().is_some_and(|p| p.kind() == MODULE) && crate::defs::name(d) == Some(b"__getattr__")
            })
            || cx.nodes_of(CALL_EXPR).any(|c| c.first_child().is_some_and(|f| f.text() == b"globals"));
        let scopes = Scopes::of(cx);
        let defined: BTreeSet<&[u8]> =
            scopes.variables().filter(|v| v.scope.kind == ScopeKind::Module).map(|v| v.name).collect();
        lists.sort_by_key(|l| l.id());
        for list in lists {
            for entry in list.children() {
                let Some(value) = string_value(unparen(entry)) else {
                    let shown = one_line(cx, entry);
                    cx.report(
                        entry,
                        format!("`{shown}` in `__all__` is not a string, so `import *` raises `TypeError`"),
                    )
                    .emit();
                    continue;
                };
                if open_ended || value.bytes || defined.contains(value.value.as_slice()) {
                    continue;
                }
                let name = String::from_utf8_lossy(&value.value).into_owned();
                cx.report(entry, format!("`__all__` lists `{name}`, which this module does not define"))
                    .note("`from module import *` raises `AttributeError` for it")
                    .emit();
            }
        }
    }
}
