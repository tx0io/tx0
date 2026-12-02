use tx0_c::kind::{
    BINARY_EXPR, CONDITIONAL_EXPR, DEFINE_DIRECTIVE, FUNCTION_DEF, IF_STMT, INT_LITERAL, MINUS, NAME_REF,
    PLUS, SIZEOF_EXPR, SLASH, STAR, WHILE_STMT,
};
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
/// constant when the file defines it as a macro of literals and operators only, or when it
/// is written in capitals and the file declares no variable of that name, as `IOV_MAX`.
/// A product whose factors a condition earlier in the function compares with a limit, as
/// in `if (n > SIZE_MAX / sizeof(T))` or `if (width > JPEG_MAX_DIMENSION)`, is left alone
/// as well.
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
                || checked_before(cx, call.node, size, &fixed)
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

/// Whether a factor is a constant written with literals, `sizeof`, or macros of literals,
/// joined by arithmetic.
fn fixed(node: SyntaxNode<'_>, scopes: &Scopes<'_>, defines: &[Define<'_>]) -> bool {
    let node = unparen(node);
    constant(node).is_some()
        || (node.kind() == BINARY_EXPR
            && operation(node).is_some_and(|o| {
                [STAR, PLUS, MINUS].contains(&o.op())
                    && fixed(o.left, scopes, defines)
                    && fixed(o.right, scopes, defines)
            }))
        || node.kind() == SIZEOF_EXPR
        || (node.kind() == NAME_REF
            && (literal_macro(node, scopes, defines) || capital_constant(node, scopes)))
}

/// Whether a name in capitals, as `IOV_MAX`, names no variable of the file: a constant
/// from a header.
fn capital_constant(name: SyntaxNode<'_>, scopes: &Scopes<'_>) -> bool {
    let text = name.text();
    text.len() > 1
        && text.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
        && text.iter().any(u8::is_ascii_uppercase)
        && !matches!(scopes.resolve(name), Target::Decl(_))
}

/// Whether a condition before the call in the same function compares a factor of the size
/// that is not a constant with a limit: a name ending in `MAX` or a quotient, as in
/// `if (n > SIZE_MAX / sizeof(T))`.
fn checked_before(
    cx: &Context<'_>,
    call: SyntaxNode<'_>,
    size: SyntaxNode<'_>,
    fixed: &dyn Fn(SyntaxNode<'_>) -> bool,
) -> bool {
    let Some(function) = call.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { return false };
    let mut factors: Vec<&[u8]> = Vec::new();
    let mut pending = vec![size];
    while let Some(node) = pending.pop() {
        let node = unparen(node);
        match operation(node).filter(|o| node.kind() == BINARY_EXPR && o.op() == STAR) {
            Some(o) => pending.extend([o.left, o.right]),
            None if !fixed(node) => factors.extend(
                std::iter::once(node)
                    .chain(node.descendants())
                    .filter(|n| n.kind() == NAME_REF)
                    .map(SyntaxNode::text),
            ),
            None => {}
        }
    }
    if factors.is_empty() {
        return false;
    }
    let start = call.text_range().start;
    function.descendants().filter(|n| n.text_range().end <= start).any(|n| {
        let condition = match n.kind() {
            k if k == IF_STMT || k == WHILE_STMT => n.first_child(),
            k if k == CONDITIONAL_EXPR => n.first_child(),
            _ => None,
        };
        condition.is_some_and(|c| {
            let text = cx.text_of(c);
            let limit = text.contains("MAX")
                || c.descendants()
                    .any(|d| operation(d).is_some_and(|o| d.kind() == BINARY_EXPR && o.op() == SLASH));
            limit && c.descendants().filter(|d| d.kind() == NAME_REF).any(|d| factors.contains(&d.text()))
        })
    })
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
