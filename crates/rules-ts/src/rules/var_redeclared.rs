use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, shape};
use crate::scope::{BindingKind, Scopes};

/// `var` lets the same name be declared again in a function without complaint, and both
/// declarations then name one variable. The second one reads as a fresh variable but may
/// receive the value left by the first, which hides mistakes when code is copied or
/// moved.
///
/// Every `var` declaration of a name after the first in the same function or file is
/// reported. Declarations with `let`, `const` and `class` cannot be repeated at all, which
/// the parser or compiler reports.
pub(crate) struct VarRedeclared(RuleInfo);

impl VarRedeclared {
    pub(crate) fn new() -> Self {
        Self(info(
            "var-redeclared",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the same name is declared twice with `var` in one function",
        ))
    }
}

impl Default for VarRedeclared {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VarRedeclared {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables() {
            let bindings: Vec<_> = scopes.bindings(var).collect();
            if bindings.len() < 2 || !bindings.iter().all(|b| b.kind == BindingKind::Var) {
                continue;
            }
            found.extend(bindings[1..].iter().map(|b| b.name));
        }
        found.sort_by_key(|t| t.text_range().start);
        for name in found {
            let message = format!(
                "`{}` is already declared with `var` in this scope",
                String::from_utf8_lossy(name.text())
            );
            cx.report_span(shape::span_of(name), crate::symbol(name.parent()), message).emit();
        }
    }
}
