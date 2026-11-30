use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{BINARY_EXPR, INDEX_EXPR, PREFIX_EXPR, SIZEOF_EXPR, SLASH, STAR, TYPE_NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::{Decl, Scopes};
use crate::syntax::{operation, unparen};
use crate::types::{Derived, derivations};

/// `sizeof(names) / sizeof(ids[0])`: the number of elements of one array is computed with
/// the element size of another, which is right only while both have elements of the same
/// size. Usually one name was copied from a line about the other array.
///
/// Both operands of `/` must be `sizeof` of names declared as arrays in the file, the right
/// one taking an element with `[0]` or `*`.
pub(crate) struct SizeofDivisionMismatch(RuleInfo);

impl SizeofDivisionMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "sizeof-division-mismatch",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the size of one array is divided by the size of an element of another array",
        ))
    }
}

impl Default for SizeofDivisionMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SizeofDivisionMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.op() == SLASH) else { continue };
            let Some(whole) = sizeof_operand(op.left).and_then(|n| array(&scopes, n)) else { continue };
            let Some(element) = sizeof_operand(op.right).and_then(element_of).and_then(|n| array(&scopes, n))
            else {
                continue;
            };
            if whole == element || whole.name.text() == element.name.text() || !as_written(&scopes, expr) {
                continue;
            }
            let (a, b) = (crate::facts::name_of(whole.name), crate::facts::name_of(element.name));
            cx.report(expr, format!("the size of `{a}` is divided by the size of an element of `{b}`"))
                .note("the element count is right only while both arrays have elements of the same size")
                .emit();
        }
    }
}

/// The expression `sizeof` is applied to, if it is not a type name.
fn sizeof_operand(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let node = unparen(node);
    if node.kind() != SIZEOF_EXPR {
        return None;
    }
    let operand = node.first_child().filter(|c| c.kind() != TYPE_NAME)?;
    Some(unparen(operand))
}

/// The array of `a[0]` or `*a`.
fn element_of(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if node.kind() == INDEX_EXPR {
        let index = node.children().nth(1)?;
        return (crate::facts::constant(index) == Some(0)).then(|| node.first_child()).flatten();
    }
    if node.kind() == PREFIX_EXPR && node.child_token(STAR).is_some() {
        return node.first_child();
    }
    None
}

/// The declaration of a name declared as an array.
fn array<'a>(scopes: &Scopes<'a>, node: SyntaxNode<'_>) -> Option<Decl<'a>> {
    let decl = scopes.decl_of(node)?;
    let array = decl.certain() && derivations(decl.declarator?)?.first() == Some(&Derived::Array);
    (array && decl.kind != crate::scope::DeclKind::Parameter).then_some(decl)
}
