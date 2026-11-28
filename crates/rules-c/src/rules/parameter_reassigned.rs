use tx0_c::kind::{ASSIGN_EXPR, FUNCTION_DEF, MINUS2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::parts::text;
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::unparen;

/// `len = len - 1;` with `len` a parameter: after the assignment the name no longer holds
/// what the caller passed, and code further down that reads it to mean the argument reads
/// something else. A local variable with a name of its own keeps both.
///
/// Assignments, increments and decrements of a parameter in the body of its function
/// count, each parameter once, at its first change.
pub(crate) struct ParameterReassigned(RuleInfo);

impl ParameterReassigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "parameter-reassigned",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a parameter is assigned a new value in the body of its function",
        ))
    }
}

impl Default for ParameterReassigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParameterReassigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut seen: Vec<Decl<'_>> = Vec::new();
        let mut found = Vec::new();
        for kind in [ASSIGN_EXPR, PREFIX_EXPR, POSTFIX_EXPR] {
            for node in cx.nodes_of(kind) {
                let Some(target) = target(node) else { continue };
                let Some(decl) = scopes.decl_of(target) else { continue };
                if decl.kind != DeclKind::Parameter {
                    continue;
                }
                let own = node.ancestors().find(|a| a.kind() == FUNCTION_DEF)
                    == decl.node.ancestors().find(|a| a.kind() == FUNCTION_DEF);
                if own {
                    found.push((node, decl));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, decl) in found {
            if seen.contains(&decl) {
                continue;
            }
            seen.push(decl);
            cx.report(node, format!("the parameter `{}` is given a new value", text(decl.name))).emit();
        }
    }
}

/// The variable an assignment, increment or decrement changes.
fn target(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if node.kind() == ASSIGN_EXPR {
        return node.first_child().map(unparen);
    }
    node.child_tokens()
        .any(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
        .then(|| node.first_child().map(unparen))
        .flatten()
}
