use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, shape};
use crate::scope::{BindingKind, ScopeKind, Scopes, Target};

/// A declaration that reuses the name of a variable from an enclosing scope hides that
/// variable for the rest of its own scope. Code written later may mean the outer one and
/// silently get the inner one, and a reader has to check which is meant at each use.
///
/// Variables, functions, classes, parameters and `catch` parameters are reported when an
/// enclosing function, block or the file declares a value of the same name. Well-known
/// globals and names declared by other scripts are not seen, and types, which live apart
/// from values, do not count.
pub(crate) struct ShadowedVariable(RuleInfo);

impl ShadowedVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "shadowed-variable",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a declaration hides a variable of an enclosing scope",
        ))
    }
}

impl Default for ShadowedVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShadowedVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables() {
            if !matches!(var.scope.kind, ScopeKind::Function | ScopeKind::Block) {
                continue;
            }
            let Some(binding) = scopes.bindings(var).next() else { continue };
            if !matches!(
                binding.kind,
                BindingKind::Var
                    | BindingKind::Let
                    | BindingKind::Const
                    | BindingKind::Function
                    | BindingKind::Class
                    | BindingKind::Parameter
                    | BindingKind::Catch
            ) {
                continue;
            }
            let Some(outer) = scopes.parent(var.scope) else { continue };
            let Target::Variable(hidden) = scopes.resolve_name_at(outer.node, var.name) else { continue };
            if hidden == var || hidden.scope.kind == ScopeKind::Class {
                continue;
            }
            found.push(binding.name);
        }
        found.sort_by_key(|t| t.text_range().start);
        for name in found {
            let message = format!(
                "`{}` hides a variable of the same name in an enclosing scope",
                String::from_utf8_lossy(name.text())
            );
            cx.report_span(shape::span_of(name), crate::symbol(name.parent()), message).emit();
        }
    }
}
