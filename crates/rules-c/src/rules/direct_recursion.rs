use tx0_c::kind::CALL_EXPR;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{DeclKind, Scopes, Target};
use crate::syntax::Call;

/// A function that calls itself uses stack in proportion to the depth of the recursion,
/// which the code does not bound; safety-related coding standards ask for loops instead.
pub(crate) struct DirectRecursion(RuleInfo);

impl DirectRecursion {
    pub(crate) fn new() -> Self {
        Self(info(
            "direct-recursion",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a function calls itself",
        ))
    }
}

impl Default for DirectRecursion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DirectRecursion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut reported: Vec<tx0_syntax::NodeId> = Vec::new();
        let found: Vec<_> = cx.nodes_of(CALL_EXPR).filter_map(Call::of).collect();
        for call in found {
            let Some(function) = crate::facts::function_of(call.node) else { continue };
            let Some((name, _)) = super::defined_name(function) else { continue };
            if call.name() != name.as_bytes() || reported.contains(&function.id()) {
                continue;
            }
            let Target::Decl(decl) = scopes.resolve(call.callee) else { continue };
            if decl.kind != DeclKind::Function {
                continue;
            }
            reported.push(function.id());
            cx.report(call.callee, format!("`{name}` calls itself")).emit();
        }
    }
}
