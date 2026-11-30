use tx0_c::kind::{
    ASSIGN_EXPR, CAST_EXPR, EQ, INDEX_EXPR, INIT_DECLARATOR, NAME_REF, PAREN_EXPR, SIZEOF_EXPR, STAR,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::{Calls, changes, function_of};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{declarator_name, operation, same_tokens, unparen};

/// `p = malloc(len); memcpy(p, s, len); p[len] = '\0';`: memory of `len` bytes has indexes
/// up to `len - 1`, so the terminating zero goes one past its end. The allocation was meant
/// to be `len + 1` bytes. The same holds for `n` elements allocated as `n * sizeof *p`.
///
/// The pointer must be a local variable given the allocation by an initializer or an
/// assignment, and the index exactly the size of the allocation, or its count of elements
/// next to a `sizeof`, made only of local variables and parameters. Neither the pointer nor
/// any variable of the index may change between the allocation and the write.
pub(crate) struct IndexAtAllocationSize(RuleInfo);

impl IndexAtAllocationSize {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-at-allocation-size",
            Tier::Strict,
            Level::Warning,
            &["bug", "security", "cwe-193"],
            "memory is written at the index of the size it was allocated with, one past its end",
        ))
    }
}

impl Default for IndexAtAllocationSize {
    fn default() -> Self {
        Self::new()
    }
}

/// Functions that allocate: the name and the positions of the size, or of the count and the
/// size of an element.
const ALLOCATORS: &[(&[u8], &[usize])] =
    &[(b"malloc", &[0]), (b"realloc", &[1]), (b"calloc", &[0, 1]), (b"reallocarray", &[1, 2])];

impl Rule for IndexAtAllocationSize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).text(&["alloc"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names: Vec<&[u8]> = ALLOCATORS.iter().map(|a| a.0).collect();
        let calls = Calls::named(cx, &names);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            let Some(&(name, positions)) = ALLOCATORS.iter().find(|a| a.0 == call.name()) else { continue };
            if !library_function(&scopes, name) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some(sizes) = positions.iter().map(|&i| args.get(i).copied()).collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let Some(pointer) = stored_in(&scopes, call.node) else { continue };
            let Some(function) = function_of(call.node) else { continue };
            let counts = counts_of(&sizes);
            if counts.iter().any(|c| !plain_names(&scopes, *c)) {
                continue;
            }
            let Some(write) = write_at(&scopes, function, call.node, pointer, &counts) else { continue };
            if !as_written(&scopes, call.node) || !as_written(&scopes, write) {
                continue;
            }
            let shown = cx.one_line(write);
            let callee = String::from_utf8_lossy(name);
            cx.report(write, format!("`{shown}` is one past the end of the memory `{callee}` allocated"))
                .label(call.node, "allocated here")
                .note("allocate one element more, or write at the size minus one")
                .emit();
        }
    }
}

/// The local pointer an allocation is stored in by an initializer or a plain assignment,
/// through parentheses and casts.
fn stored_in<'a>(scopes: &Scopes<'a>, call: SyntaxNode<'_>) -> Option<Decl<'a>> {
    let mut value = call;
    let mut parent = value.parent()?;
    while parent.kind() == PAREN_EXPR || parent.kind() == CAST_EXPR {
        value = parent;
        parent = value.parent()?;
    }
    let decl = if parent.kind() == ASSIGN_EXPR && parent.child_token(EQ).is_some() {
        let op = operation(parent)?;
        if op.right != value || unparen(op.left).kind() != NAME_REF {
            return None;
        }
        scopes.decl_of(op.left)?
    } else if parent.kind() == INIT_DECLARATOR {
        scopes.declared(declarator_name(parent.first_child()?)?)?
    } else {
        return None;
    };
    (decl.kind == DeclKind::Local).then_some(decl)
}

/// The counts of elements a size may stand for: the size itself, or the factors of a
/// product with `sizeof` other than the `sizeof`. For `calloc`, the count argument.
fn counts_of<'a>(sizes: &[SyntaxNode<'a>]) -> Vec<SyntaxNode<'a>> {
    if let [count, element] = sizes {
        return if unparen(*element).kind() == SIZEOF_EXPR { vec![unparen(*count)] } else { Vec::new() };
    }
    let Some(&size) = sizes.first() else { return Vec::new() };
    let size = unparen(size);
    if let Some(op) = operation(size).filter(|o| size.kind() == tx0_c::kind::BINARY_EXPR && o.op() == STAR) {
        let (left, right) = (unparen(op.left), unparen(op.right));
        return match (left.kind() == SIZEOF_EXPR, right.kind() == SIZEOF_EXPR) {
            (true, false) => vec![right],
            (false, true) => vec![left],
            _ => Vec::new(),
        };
    }
    vec![size]
}

/// Whether an expression is a name, or arithmetic of names, of local variables and
/// parameters only, which a write further down can be compared with by its tokens.
fn plain_names(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let mut names = 0;
    for node in std::iter::once(expr).chain(expr.descendants()) {
        let kind = node.kind();
        if kind == NAME_REF {
            if !scopes.decl_of(node).is_some_and(|d| matches!(d.kind, DeclKind::Local | DeclKind::Parameter))
            {
                return false;
            }
            names += 1;
        } else if !(kind == PAREN_EXPR || kind == tx0_c::kind::BINARY_EXPR) {
            return false;
        }
    }
    names > 0
}

/// The first `pointer[count] = ...` after the allocation in the function, if neither the
/// pointer nor a variable of the count changes before it.
fn write_at<'a>(
    scopes: &Scopes<'_>,
    function: SyntaxNode<'a>,
    call: SyntaxNode<'_>,
    pointer: Decl<'_>,
    counts: &[SyntaxNode<'_>],
) -> Option<SyntaxNode<'a>> {
    let after = call.text_range().end;
    let variables: Vec<Decl<'_>> = counts
        .iter()
        .flat_map(|c| std::iter::once(*c).chain(c.descendants()))
        .filter_map(|n| scopes.decl_of(n).filter(|_| n.kind() == NAME_REF))
        .collect();
    for node in function.descendants().skip_while(|n| n.text_range().start < after) {
        let kind = node.kind();
        if kind == INDEX_EXPR
            && node
                .first_child()
                .is_some_and(|b| unparen(b).kind() == NAME_REF && scopes.decl_of(b) == Some(pointer))
            && node.children().nth(1).is_some_and(|i| counts.iter().any(|c| same_tokens(unparen(i), *c)))
            && node.parent().is_some_and(|p| {
                p.kind() == ASSIGN_EXPR && p.child_token(EQ).is_some() && p.first_child() == Some(node)
            })
        {
            return Some(node);
        }
        let changing =
            kind == ASSIGN_EXPR || kind == tx0_c::kind::PREFIX_EXPR || kind == tx0_c::kind::POSTFIX_EXPR;
        if changing
            && node.first_child().map(unparen).is_some_and(|t| t.kind() == NAME_REF)
            && (changes(scopes, node, pointer) || variables.iter().any(|v| changes(scopes, node, *v)))
        {
            return None;
        }
    }
    None
}
