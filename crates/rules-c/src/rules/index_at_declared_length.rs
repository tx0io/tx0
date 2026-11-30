use tx0_c::kind::{ARRAY_DECLARATOR, BINARY_EXPR, FOR_STMT, INDEX_EXPR, LITERAL, LT_EQ, NAME_REF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::{Direction, for_parts, stepped, text};
use super::{as_written, info};
use crate::facts::refers_to;
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{declarator_name_node, operation, same_tokens, unparen};
use crate::types::{Derived, derivations};

/// `char name[NAME_MAX]; ... name[NAME_MAX] = '\0';`: an array declared with `N` elements
/// has indexes up to `N - 1`, so indexing it with the expression it was declared with
/// reaches one past its end. `for (i = 0; i <= N; i++) a[i] = ...` does the same on its last
/// step. The length is usually a macro, which is why the index went unnoticed.
///
/// The array must be declared in the file with one dimension, not as a parameter or a
/// field, and its length written with a name, as a macro or a constant: literal lengths are
/// `constant-index-out-of-bounds`' and `loop-past-array-end`'s. The index, or the bound of a
/// loop that counts up with `<=` and indexes the array with its counter, must be the same
/// tokens as the length. `&a[N]`, the address one past the end, is valid C and left alone,
/// and so is an index under `sizeof`.
pub(crate) struct IndexAtDeclaredLength(RuleInfo);

impl IndexAtDeclaredLength {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-at-declared-length",
            Tier::Strict,
            Level::Warning,
            &["bug", "security", "cwe-193"],
            "an array is indexed with the length it was declared with, one past its last element",
        ))
    }
}

impl Default for IndexAtDeclaredLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexAtDeclaredLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INDEX_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx.nodes_of(INDEX_EXPR).collect();
        for index_expr in found {
            let (Some(base), Some(index)) = (index_expr.first_child(), index_expr.children().nth(1)) else {
                continue;
            };
            if unparen(base).kind() != NAME_REF || address_only(index_expr) {
                continue;
            }
            let Some(array) = scopes.decl_of(base) else { continue };
            let Some(length) = declared_length(&array) else { continue };
            let index = unparen(index);
            if same_tokens(index, length) {
                if as_written(&scopes, index_expr) {
                    let (name, shown) = (text(array.name), cx.one_line(length));
                    cx.report(
                        index_expr,
                        format!("`{name}` has `{shown}` elements, so `{name}[{shown}]` is one past its end"),
                    )
                    .label(array.node, "declared here")
                    .emit();
                }
                continue;
            }
            let Some(counter) = scopes.decl_of(index).filter(|_| index.kind() == NAME_REF) else { continue };
            let Some(bound) = inclusive_bound(&scopes, index_expr, counter) else { continue };
            if same_tokens(unparen(bound), length) && as_written(&scopes, index_expr) {
                let (name, shown, i) = (text(array.name), cx.one_line(length), text(counter.name));
                cx.report(
                    index_expr,
                    format!("on the last step `{i}` is `{shown}`, the length of `{name}`, one past its end"),
                )
                .label(bound, "the loop runs up to and including this bound")
                .note("count with `<` instead of `<=`")
                .emit();
            }
        }
    }
}

/// The length an array is declared with when it is a name or an expression with names,
/// for an array of one dimension declared in the file, not as a parameter or a field.
fn declared_length<'a>(decl: &Decl<'a>) -> Option<SyntaxNode<'a>> {
    if !matches!(decl.kind, DeclKind::Local | DeclKind::StaticLocal | DeclKind::Global) || !decl.certain() {
        return None;
    }
    let declarator = decl.declarator?;
    if derivations(declarator)? != [Derived::Array] {
        return None;
    }
    let name = declarator_name_node(declarator)?;
    let array = name.parent().filter(|p| p.kind() == ARRAY_DECLARATOR)?;
    let size = array.children().find(|c| *c != name)?;
    let size = unparen(size);
    let named = size.kind() == NAME_REF || size.kind() == BINARY_EXPR;
    (named && size.kind() != LITERAL && size.descendants().any(|n| n.kind() == NAME_REF)).then_some(size)
}

/// The bound of the `for` loop around an index whose counter it is, when the loop counts
/// the counter up and compares it with `<=`.
fn inclusive_bound<'a>(
    scopes: &Scopes<'_>,
    index: SyntaxNode<'a>,
    counter: Decl<'_>,
) -> Option<SyntaxNode<'a>> {
    let stmt = index.ancestors().find(|a| a.kind() == FOR_STMT)?;
    let parts = for_parts(stmt)?;
    let body = parts.body?;
    if !index.ancestors().any(|a| a == body) {
        return None;
    }
    let (stepped_counter, direction) = stepped(scopes, parts.step?)?;
    if stepped_counter != counter || direction != Direction::Up {
        return None;
    }
    let condition = unparen(parts.condition?);
    let op = operation(condition).filter(|o| condition.kind() == BINARY_EXPR && o.op() == LT_EQ)?;
    refers_to(scopes, unparen(op.left), counter).then_some(op.right)
}

/// Whether an index only computes an address, `&a[N]`, or stands under `sizeof`, so that
/// nothing reads or writes the element.
fn address_only(index: SyntaxNode<'_>) -> bool {
    let mut node = index;
    while let Some(parent) = node.parent().filter(|p| p.kind() == tx0_c::kind::PAREN_EXPR) {
        node = parent;
    }
    let under_amp = node
        .parent()
        .is_some_and(|p| p.kind() == tx0_c::kind::PREFIX_EXPR && p.child_token(tx0_c::kind::AMP).is_some());
    under_amp || index.ancestors().any(|a| a.kind() == tx0_c::kind::SIZEOF_EXPR)
}
