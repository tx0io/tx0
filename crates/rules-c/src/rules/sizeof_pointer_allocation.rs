use tx0_c::kind::{
    ASSIGN_EXPR, BINARY_EXPR, CAST_EXPR, EQ, INIT_DECLARATOR, PAREN_EXPR, STAR, STRUCT_SPEC, UNION_SPEC,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::sizeof_pointer_length::sizeof_operand;
use super::{as_written, info, library_function};
use crate::facts::{Calls, name_of};
use crate::scope::{Decl, Scopes};
use crate::syntax::{operation, unparen};
use crate::types::{Base, Derived, decl_type, derivations};

/// `p = malloc(sizeof(p))` or `p = malloc(n * sizeof(p))`: the size is that of the
/// pointer, 4 or 8 bytes, where the size of what it points to, `sizeof(*p)`, was meant;
/// the block is too small for a struct and writes run past its end.
///
/// The pointer that receives the result must be the one under `sizeof`, declared in the
/// file as a pointer to something that is not a pointer, so that the two sizes differ.
pub(crate) struct SizeofPointerAllocation(RuleInfo);

impl SizeofPointerAllocation {
    pub(crate) fn new() -> Self {
        Self(info(
            "sizeof-pointer-allocation",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-131"],
            "memory for what a pointer points to is allocated with the size of the pointer itself",
        ))
    }
}

impl Default for SizeofPointerAllocation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SizeofPointerAllocation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["malloc", "calloc", "realloc"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"malloc", b"calloc", b"realloc"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(target) = receiver(&scopes, call.node) else { continue };
            let Some(args) = call.arguments() else { continue };
            let sizes: &[usize] = match call.name() {
                b"malloc" => &[0],
                b"calloc" => &[0, 1],
                _ => &[1],
            };
            let hit =
                sizes.iter().filter_map(|&i| args.get(i)).find_map(|a| pointer_size(&scopes, *a, target));
            let Some(size) = hit else { continue };
            if !single_pointer(&scopes, &target) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = name_of(target.name);
            cx.report(
                size,
                format!("`sizeof({name})` is the size of the pointer, not of what `{name}` points to"),
            )
            .note(format!("the block is probably too small; `sizeof(*{name})` was meant"))
            .emit();
        }
    }
}

/// The variable that receives the result of an allocation, through casts and
/// parentheses: the target of `p = malloc(...)` or the declarator of `T *p = malloc(...)`.
fn receiver<'a>(scopes: &Scopes<'a>, call: SyntaxNode<'_>) -> Option<Decl<'a>> {
    let mut node = call;
    let mut parent = node.parent()?;
    while parent.kind() == CAST_EXPR || parent.kind() == PAREN_EXPR {
        node = parent;
        parent = node.parent()?;
    }
    if parent.kind() == ASSIGN_EXPR && parent.child_token(EQ).is_some() && parent.first_child() != Some(node)
    {
        return scopes.decl_of(parent.first_child()?);
    }
    if parent.kind() == INIT_DECLARATOR {
        let name = crate::syntax::declarator_name(parent.first_child()?)?;
        let function = crate::facts::function_of(parent)?;
        return function
            .descendants()
            .filter(|n| n.kind() == tx0_c::kind::NAME_REF && n.text() == name.text())
            .find_map(|n| scopes.decl_of(n).filter(|d| d.node == parent));
    }
    None
}

/// The `sizeof` of the variable in a size argument: `sizeof(p)` itself, or a factor of
/// a product.
fn pointer_size<'a>(scopes: &Scopes<'_>, size: SyntaxNode<'a>, target: Decl<'_>) -> Option<SyntaxNode<'a>> {
    let size = unparen(size);
    if let Some(op) = operation(size).filter(|o| size.kind() == BINARY_EXPR && o.op() == STAR) {
        return pointer_size(scopes, op.left, target).or_else(|| pointer_size(scopes, op.right, target));
    }
    let operand = sizeof_operand(size)?;
    (scopes.decl_of(operand) == Some(target)).then_some(size)
}

/// Whether a variable is declared as a pointer to something other than a pointer.
fn single_pointer(scopes: &Scopes<'_>, decl: &Decl<'_>) -> bool {
    if let Some(ty) = decl_type(scopes, decl) {
        return ty.derived == [Derived::Pointer { volatile: false }] && ty.base != Base::Void;
    }
    let pointer = decl
        .declarator
        .and_then(derivations)
        .is_some_and(|d| matches!(d.as_slice(), [Derived::Pointer { .. }]));
    let record = decl
        .specifiers
        .is_some_and(|s| s.children().any(|c| c.kind() == STRUCT_SPEC || c.kind() == UNION_SPEC));
    decl.certain() && pointer && record
}
