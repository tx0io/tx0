use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{ASSIGN_STMT, CALL_EXPR, LIST_EXPR, NAME, PAREN_EXPR, STARRED_EXPR, TUPLE_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{BindingKind, ScopeKind, Scopes};

/// `result = compute()` in a function, with `result` never read: either the value was
/// meant to be used and is not, or the assignment is left over. Only the call needs to
/// stay.
///
/// Reported are local variables of functions that are only ever assigned, never read,
/// not even by a nested function. Left alone are names starting with `_`, names bound by
/// unpacking several targets, as in `key, _value = item`, and functions that call
/// `locals()`, `vars()`, `eval` or `exec`, which can read any local.
pub(crate) struct UnusedVariable(RuleInfo);

impl UnusedVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-variable",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a local variable is assigned but never read",
        ))
    }
}

impl Default for UnusedVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.nodes_of(ASSIGN_STMT).len() == 0 {
            return;
        }
        let dynamic: Vec<_> = cx
            .nodes_of(CALL_EXPR)
            .filter(|c| {
                c.first_child().is_some_and(|f| {
                    f.kind() == NAME && matches!(f.text(), b"locals" | b"vars" | b"eval" | b"exec")
                })
            })
            .collect();
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables() {
            if var.scope.kind != ScopeKind::Function || var.name.starts_with(b"_") || scopes.reads(var) > 0 {
                continue;
            }
            let bindings: Vec<_> = scopes.bindings(var).collect();
            if bindings.iter().any(|b| b.kind != BindingKind::Assignment) {
                continue;
            }
            // Names bound together with others, as in `a, b = pair`, are often unpacked for
            // one of them only.
            let unpacked = bindings.iter().any(|b| {
                b.name.parent().parent().is_some_and(|p| {
                    let mut p = p;
                    while p.kind() == PAREN_EXPR || p.kind() == STARRED_EXPR {
                        match p.parent() {
                            Some(up) => p = up,
                            None => break,
                        }
                    }
                    p.kind() == TUPLE_EXPR || p.kind() == LIST_EXPR
                })
            });
            if unpacked {
                continue;
            }
            let function = var.scope.node;
            if dynamic.iter().any(|c| c.ancestors().any(|a| a == function)) {
                continue;
            }
            found.push(bindings[0].name);
        }
        found.sort_by_key(|t| t.id());
        for name in found {
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            let range = name.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(name.parent()),
                format!("`{shown}` is assigned but never read"),
            )
            .emit();
        }
    }
}
