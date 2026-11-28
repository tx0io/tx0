use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::BLOCK;

use super::info;
use crate::scope::{Access, BindingKind, Scopes};

/// A `var` declared in an `if` or loop body is visible in the whole function, so code
/// after the block can read it, but only gets a value if the block ran. Declaring it
/// before the block with `let` shows where it lives.
///
/// Reported are references to a `var` declared in a block that are outside that block,
/// in the same function.
pub(crate) struct VarEscapesBlock(RuleInfo);

impl VarEscapesBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "var-escapes-block",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `var` declared inside a block is used after that block, relying on function scope",
        ))
    }
}

impl Default for VarEscapesBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VarEscapesBlock {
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
            let function = crate::syntax::enclosing_function(binding.node);
            let Some(block) = binding.node.ancestors().take_while(|a| Some(*a) != function).find(|a| {
                a.kind() == BLOCK && a.parent().is_some_and(|p| !crate::syntax::FUNCTIONS.contains(&p.kind()))
            }) else {
                continue;
            };
            let range = block.text_range();
            let outside = scopes.references(var).filter(|r| r.access != Access::Declaration).find(|r| {
                let at = r.token.text_range().start;
                at < range.start || at >= range.end
            });
            if let Some(reference) = outside {
                cx.report(
                    reference.token.parent(),
                    format!(
                        "`{}` is declared inside a block and used outside it",
                        String::from_utf8_lossy(var.name)
                    ),
                )
                .emit();
            }
        }
    }
}
