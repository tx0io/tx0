use tx0_c::kind::{BINARY_EXPR, DEFINE_DIRECTIVE, INT_LITERAL, NAME_REF, SIZEOF_EXPR, STAR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::directives::Define;
use crate::facts::{Calls, constant};
use crate::scope::{Scopes, Target};
use crate::syntax::{operation, unparen};

/// `malloc(count * size)`: if the product wraps around, a small block is allocated and
/// the code that fills it writes far past its end. `calloc(count, size)` checks the
/// multiplication, and so does an explicit test before it.
///
/// A product of constants and `sizeof` only is left alone, and so is one whose factors
/// include the size of a character, which is 1 and multiplies nothing. A name counts as a
/// constant when the file defines it as a macro of literals and operators only.
pub(crate) struct AllocationSizeProduct(RuleInfo);

impl AllocationSizeProduct {
    pub(crate) fn new() -> Self {
        Self(info(
            "allocation-size-product",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-190"],
            "the size given to `malloc` or `realloc` is a product that may overflow unchecked",
        ))
    }
}

impl Default for AllocationSizeProduct {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AllocationSizeProduct {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["malloc", "realloc"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let defines: Vec<_> = cx.nodes_of(DEFINE_DIRECTIVE).filter_map(Define::of).collect();
        let fixed = |n: SyntaxNode<'_>| fixed(n, &scopes, &defines);
        for call in Calls::named(cx, &[b"malloc", b"realloc"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let index = usize::from(call.name() == b"realloc");
            let Some(size) = args.get(index).map(|s| unparen(*s)) else { continue };
            let Some(op) = operation(size).filter(|o| size.kind() == BINARY_EXPR && o.op() == STAR) else {
                continue;
            };
            if (fixed(op.left) && fixed(op.right))
                || unit(op.left)
                || unit(op.right)
                || !as_written(&scopes, call.node)
            {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(
                size,
                format!("the size given to `{name}` is a product that is not checked for overflow"),
            )
            .note("`calloc` checks the multiplication; otherwise test the factors first")
            .emit();
        }
    }
}

/// Whether a factor is a constant written with literals, `sizeof`, or macros of literals.
fn fixed(node: SyntaxNode<'_>, scopes: &Scopes<'_>, defines: &[Define<'_>]) -> bool {
    let node = unparen(node);
    constant(node).is_some()
        || (node.kind() == BINARY_EXPR
            && operation(node).is_some_and(|o| {
                o.op() == STAR && fixed(o.left, scopes, defines) && fixed(o.right, scopes, defines)
            }))
        || node.kind() == SIZEOF_EXPR
        || (node.kind() == NAME_REF && literal_macro(node, scopes, defines))
}

/// Whether a name is a macro that every definition of it in the file makes a constant of
/// literals and operators, as `#define COUNT (16 * 1024)`.
fn literal_macro(name: SyntaxNode<'_>, scopes: &Scopes<'_>, defines: &[Define<'_>]) -> bool {
    if !matches!(scopes.resolve(name), Target::Macro) {
        return false;
    }
    let Some(text) = name.first_token().map(tx0_syntax::SyntaxToken::text) else { return false };
    let mut found = defines.iter().filter(|d| d.name.text() == text).peekable();
    found.peek().is_some()
        && found.all(|d| {
            let body = d.body_tokens();
            d.params.is_none()
                && body.iter().any(|t| t.kind() == INT_LITERAL)
                && body
                    .iter()
                    .all(|t| t.kind() == INT_LITERAL || t.text().iter().all(|b| b"()+-*/<>|&~".contains(b)))
        })
}

/// Whether a factor is the size of a character type, which is 1.
fn unit(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    if node.kind() != SIZEOF_EXPR {
        return constant(node) == Some(1);
    }
    let text: Vec<u8> =
        node.tokens().flat_map(|t| t.text().iter().copied()).filter(|b| !b.is_ascii_whitespace()).collect();
    matches!(
        &text[..],
        b"sizeof(char)"
            | b"sizeof(signedchar)"
            | b"sizeof(unsignedchar)"
            | b"sizeof(uint8_t)"
            | b"sizeof(int8_t)"
    )
}
