use tx0_c::kind::{AMP, ASSIGN_EXPR, COMPOUND_STMT, EQ, FUNCTION_DEF, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::{operation, unparen};
use crate::types::decl_type;

/// `{ char tmp[16]; p = tmp; } use(p);`: the variable's lifetime ends with its block, so
/// the pointer dangles as soon as the block is left, and reading through it later reads
/// memory that other variables may reuse.
///
/// The pointer must be a local variable declared outside the block, and it must be read
/// after the block before being assigned again.
pub(crate) struct BlockAddressEscapes(RuleInfo);

impl BlockAddressEscapes {
    pub(crate) fn new() -> Self {
        Self(info(
            "block-address-escapes",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-562"],
            "the address of a variable of an inner block is stored in a pointer that is used after the block ends",
        ))
    }
}

impl Default for BlockAddressEscapes {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BlockAddressEscapes {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx.nodes_of(ASSIGN_EXPR).collect();
        for expr in found {
            let Some(op) = operation(expr).filter(|o| o.op() == EQ) else { continue };
            let Some(pointer) = scopes.decl_of(op.left).filter(|d| d.kind == DeclKind::Local) else {
                continue;
            };
            let value = unparen(op.right);
            let target =
                if value.kind() == PREFIX_EXPR && value.first_token().is_some_and(|t| t.kind() == AMP) {
                    value.first_child().and_then(|v| scopes.decl_of(v))
                } else {
                    scopes.decl_of(value).filter(|d| decl_type(&scopes, d).is_some_and(|t| t.is_array()))
                };
            let Some(target) = target.filter(|d| d.kind == DeclKind::Local) else { continue };
            let Some(block) = target.node.ancestors().find(|a| a.kind() == COMPOUND_STMT) else { continue };
            let Some(pointer_block) = pointer.node.ancestors().find(|a| a.kind() == COMPOUND_STMT) else {
                continue;
            };
            // The pointer outlives the block: its own block encloses the target's.
            if pointer_block == block
                || !block.ancestors().any(|a| a == pointer_block)
                || !expr.ancestors().any(|a| a == block)
            {
                continue;
            }
            let Some(function) = expr.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { continue };
            let end = block.text_range().end;
            // Assigned again before the block ends, the pointer no longer points into it.
            let reassigned = scopes.references(pointer).any(|t| {
                let r = t.text_range();
                r.start > expr.text_range().end && r.end <= end && assigned_there(t.parent())
            });
            if reassigned {
                continue;
            }
            let Some(later) = scopes.references(pointer).find(|t| t.text_range().start >= end) else {
                continue;
            };
            let use_node = later.parent();
            if assigned_there(use_node)
                || use_node.text_range().end > function.text_range().end
                || !as_written(&scopes, expr)
            {
                continue;
            }
            if use_node.ancestors().any(|a| {
                a.kind() == tx0_c::kind::WHILE_STMT
                    || a.kind() == tx0_c::kind::FOR_STMT
                    || a.kind() == tx0_c::kind::DO_STMT
            }) {
                continue;
            }
            let (p, t) = (crate::facts::name_of(pointer.name), crate::facts::name_of(target.name));
            cx.report(expr, format!("`{p}` points to `{t}`, whose block ends before `{p}` is used again"))
                .label(use_node, "used here")
                .emit();
        }
    }
}

/// Whether a name is the target of a plain assignment.
fn assigned_there(name: SyntaxNode<'_>) -> bool {
    name.parent().is_some_and(|p| {
        p.kind() == ASSIGN_EXPR && p.first_child() == Some(name) && operation(p).is_some_and(|o| o.op() == EQ)
    })
}
