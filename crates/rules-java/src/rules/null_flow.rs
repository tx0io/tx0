//! Dereferences of values that are null on some path, from the nullness analysis of the
//! shared IR, mapped back to the source and filtered for what the source shows.

use std::collections::BTreeMap;

use tx0_ir::{Body, Inst, Place, Span, ValueId};
use tx0_java::kind::{ASSIGN_EXPR, BINARY_EXPR, DECLARATOR, LITERAL, NAME_REF, NULL_KW};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use super::flow::{Flow, node_at, null_pointer_caught};
use crate::scope::{Scopes, Variable};
use crate::syntax::{operation, unparen};

/// The value an instruction needs to be not null, as the nullness analysis sees it.
pub(crate) fn dereferenced(inst: &Inst) -> Option<ValueId> {
    match inst {
        Inst::Load { place, .. } => place.dereferenced(),
        Inst::Store { place, .. } => match *place {
            Place::Index { base, .. } | Place::Dynamic { base, .. } => Some(base),
            _ => place.dereferenced(),
        },
        _ => None,
    }
}

/// A dereference of a local variable that is null on some path to it.
pub(crate) struct NullUse<'a> {
    /// The expression that is dereferenced.
    pub(crate) node: SyntaxNode<'a>,
    pub(crate) var: Variable<'a>,
    /// Null on every path, in every copy the lowering makes of the code.
    pub(crate) always: bool,
}

/// The dereferences of local variables that are null on some path, in source order. A
/// variable counts only if the source compares it with `null` or assigns `null` to it, so
/// that what the analysis assumes on the other side of a type test does not count; and a
/// dereference in a `try` block that catches `NullPointerException` or a supertype is left
/// out, since it may be meant to throw.
pub(crate) fn null_uses<'a>(cx: &Context<'a>) -> Vec<NullUse<'a>> {
    let flow = Flow::of(cx);
    let tree = cx.tree();
    // For each span of a dereference: how many copies there are, how many are null on
    // some path, how many on every path, and the variable's name.
    let mut spans: BTreeMap<Span, (u32, u32, u32)> = BTreeMap::new();
    for (body, facts) in flow.bodies() {
        if !has_null(body) {
            continue;
        }
        let nullness = facts.nullness(body);
        if !nullness.results.complete {
            continue;
        }
        let mut nulls = nullness.derefs.iter().peekable();
        for id in body.block_ids() {
            if !nullness.results.start[id.index()].is_reached() {
                continue;
            }
            let block = body.block(id);
            for (i, inst) in block.insts.iter().enumerate() {
                if dereferenced(inst).is_none() {
                    continue;
                }
                let entry = spans.entry(block.spans[i]).or_insert((0, 0, 0));
                entry.0 += 1;
                while nulls.peek().is_some_and(|d| (d.block, d.inst) < (id, i)) {
                    nulls.next();
                }
                if let Some(d) = nulls.peek().filter(|d| (d.block, d.inst) == (id, i)) {
                    let named = body.value(d.value).name.is_some();
                    if named {
                        entry.1 += 1;
                        entry.2 += u32::from(d.always);
                    }
                }
            }
        }
    }
    let scopes = Scopes::of(cx);
    let mut out = Vec::new();
    for (span, (copies, maybe, always)) in spans {
        if maybe == 0 {
            continue;
        }
        let Some(node) = node_at(tree, span) else { continue };
        let Some((node, var)) = dereferenced_variable(&scopes, node) else { continue };
        if null_pointer_caught(node) || !mentions_null(&scopes, var) || placeholder(&scopes, var) {
            continue;
        }
        out.push(NullUse { node, var, always: always == copies });
    }
    out
}

/// Whether a body has a null constant at all; without one nothing can be null.
fn has_null(body: &Body) -> bool {
    body.blocks
        .iter()
        .flat_map(|b| &b.insts)
        .any(|i| matches!(i, Inst::Const { value: tx0_ir::Constant::Null, .. }))
}

/// The local variable a dereference goes through, and the expression that is
/// dereferenced: the receiver of a call, the object of a field access or the array of an
/// element assignment.
fn dereferenced_variable<'a>(
    scopes: &Scopes<'a>,
    node: SyntaxNode<'a>,
) -> Option<(SyntaxNode<'a>, Variable<'a>)> {
    use tx0_java::kind::{ARRAY_ACCESS, FIELD_ACCESS};
    let mut object = node;
    if node.kind() == FIELD_ACCESS {
        object = node.first_child()?;
    } else if node.kind() == ASSIGN_EXPR {
        let target = unparen(operation(node)?.left);
        if target.kind() != FIELD_ACCESS && target.kind() != ARRAY_ACCESS {
            return None;
        }
        object = target.first_child()?;
    }
    let var = super::facts::local_var(scopes, object)?;
    Some((unparen(object), var))
}

/// Whether the source compares a variable with `null` or assigns `null` to it.
fn mentions_null(scopes: &Scopes<'_>, var: Variable<'_>) -> bool {
    let is_null = |n: SyntaxNode<'_>| {
        let n = unparen(n);
        n.kind() == LITERAL && n.first_token().is_some_and(|t| t.kind() == NULL_KW)
    };
    if var.node.kind() == DECLARATOR && var.node.children().last().is_some_and(is_null) {
        return true;
    }
    scopes.references(var).any(|r| {
        let name = r.parent();
        if name.kind() != NAME_REF {
            return false;
        }
        let mut up = name;
        while let Some(p) = up.parent().filter(|p| p.kind() == tx0_java::kind::PAREN_EXPR) {
            up = p;
        }
        let Some(parent) = up.parent() else { return false };
        let Some(op) = operation(parent) else { return false };
        match parent.kind() {
            k if k == BINARY_EXPR => {
                (op.operator == "==" || op.operator == "!=") && (is_null(op.left) || is_null(op.right))
            }
            k if k == ASSIGN_EXPR => op.operator == "=" && op.left == up && is_null(op.right),
            _ => false,
        }
    })
}

/// Whether a variable is declared `null` and nothing ever assigns it or compares it with
/// anything, as in sample code that only shows a call: a stand-in, not a bug.
fn placeholder(scopes: &Scopes<'_>, var: Variable<'_>) -> bool {
    use tx0_java::kind::NAME_REF;
    var.node.kind() == DECLARATOR
        && scopes.references(var).all(|r| {
            let name = r.parent();
            name.kind() == NAME_REF && super::flow::reads_value(r) && !compared(name)
        })
}

/// Whether a name is an operand of `==` or `!=`.
fn compared(name: SyntaxNode<'_>) -> bool {
    let mut up = name;
    while let Some(p) = up.parent().filter(|p| p.kind() == tx0_java::kind::PAREN_EXPR) {
        up = p;
    }
    up.parent()
        .and_then(|p| operation(p).filter(|_| p.kind() == BINARY_EXPR))
        .is_some_and(|o| o.operator == "==" || o.operator == "!=")
}
