use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{Access, BindingKind, Scopes};
use crate::syntax::{LOOPS, enclosing_function};

/// `var` declarations are hoisted: the variable exists from the start of the function but
/// holds `undefined` until the declaration runs. Reading it earlier gives `undefined`
/// silently, where `let` and `const` would throw and point at the mistake.
///
/// Reported are reads of a `var` that come before its only declaration in the text, in
/// the same function and outside nested functions and loops.
pub(crate) struct VarReadBeforeDeclared(RuleInfo);

impl VarReadBeforeDeclared {
    pub(crate) fn new() -> Self {
        Self(info(
            "var-read-before-declared",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `var` is read before its declaration in the same function, where it is still `undefined`",
        ))
    }
}

impl Default for VarReadBeforeDeclared {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VarReadBeforeDeclared {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("var ") {
            return;
        }
        let scopes = Scopes::of(cx);
        for var in scopes.variables() {
            let mut bindings = scopes.bindings(var);
            let (Some(binding), None) = (bindings.next(), bindings.next()) else { continue };
            if binding.kind != BindingKind::Var {
                continue;
            }
            let declared_at = binding.name.text_range().start;
            let function = enclosing_function(binding.node);
            for reference in scopes.references(var) {
                if reference.access != Access::Read || reference.token.text_range().start >= declared_at {
                    continue;
                }
                let node = reference.token.parent();
                if enclosing_function(node) != function
                    || node.ancestors().any(|a| {
                        LOOPS.contains(&a.kind())
                            && function.is_none_or(|f| a.text_range().start > f.text_range().start)
                    })
                {
                    continue;
                }
                cx.report(
                    node,
                    format!(
                        "`{}` is read before its `var` declaration and is `undefined` here",
                        String::from_utf8_lossy(var.name)
                    ),
                )
                .emit();
                break;
            }
        }
    }
}
