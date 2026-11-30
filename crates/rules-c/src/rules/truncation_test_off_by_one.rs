use tx0_c::kind::{
    ASSIGN_EXPR, BINARY_EXPR, CALL_EXPR, CAST_EXPR, EQ, GT, GT_EQ, INIT_DECLARATOR, LT, LT_EQ, PAREN_EXPR,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::{Calls, changes, function_of};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{declarator_name, operation, same_tokens, unparen};

/// `n = snprintf(buf, sizeof buf, ...); if (n > sizeof buf) ...`: `snprintf` returns the
/// length the whole output would have had, without the terminating zero, so the output was
/// cut short when that length is the size of the buffer or more. A length equal to the size
/// passes the test although the last character was dropped for the zero. The same holds for
/// `strlcpy` and `strlcat`. The test for truncation is `n >= sizeof buf`.
///
/// The result must be compared directly, or through a local variable it was stored in that
/// does not change before the comparison, with exactly the size given to the call, by `>`,
/// or by `<=` as a test that the output fit. A size of zero, which only measures the
/// output, is left alone.
pub(crate) struct TruncationTestOffByOne(RuleInfo);

impl TruncationTestOffByOne {
    pub(crate) fn new() -> Self {
        Self(info(
            "truncation-test-off-by-one",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-193"],
            "the result of `snprintf` or `strlcpy` is compared with the buffer size by `>` or `<=`, which misses a truncation by one character",
        ))
    }
}

impl Default for TruncationTestOffByOne {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions whose result is the length they tried to produce, with the position of
/// the size of the buffer.
const MEASURING: &[(&[u8], usize)] = &[(b"snprintf", 1), (b"vsnprintf", 1), (b"strlcpy", 2), (b"strlcat", 2)];

impl Rule for TruncationTestOffByOne {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["snprintf", "strlcpy", "strlcat"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names: Vec<&[u8]> = MEASURING.iter().map(|m| m.0).collect();
        let calls = Calls::named(cx, &names);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            let Some(&(name, position)) = MEASURING.iter().find(|m| m.0 == call.name()) else { continue };
            if !library_function(&scopes, name) {
                continue;
            }
            let Some(size) = call.arguments().and_then(|a| a.get(position).copied()) else { continue };
            // A size of zero only measures the output, as in `vsnprintf(NULL, 0, ...)`.
            if crate::facts::constant(size) == Some(0) {
                continue;
            }
            let value = outermost(call.node);
            let comparison = match value.parent() {
                Some(p) if p.kind() == BINARY_EXPR => wrong_test(p, |x| x == value, size).then_some(p),
                Some(_) => stored_in(&scopes, value).and_then(|d| later_test(&scopes, call.node, d, size)),
                None => None,
            };
            let Some(comparison) = comparison else { continue };
            if !as_written(&scopes, call.node) || !as_written(&scopes, comparison) {
                continue;
            }
            let callee = String::from_utf8_lossy(name);
            let shown = cx.one_line(size);
            cx.report(
                comparison,
                format!("`{callee}` cut the output short also when its result equals `{shown}`, which this test lets pass"),
            )
            .label(call.node, "the result is the length without the terminating zero")
            .note("compare with `>=` for truncation, or `<` for output that fit")
            .emit();
        }
    }
}

/// The expression a call is the value of, through parentheses and casts.
fn outermost(call: SyntaxNode<'_>) -> SyntaxNode<'_> {
    let mut value = call;
    while let Some(parent) = value.parent().filter(|p| p.kind() == PAREN_EXPR || p.kind() == CAST_EXPR) {
        value = parent;
    }
    value
}

/// An expression without the parentheses and casts around it.
fn bare(expr: SyntaxNode<'_>) -> SyntaxNode<'_> {
    let mut node = unparen(expr);
    while node.kind() == CAST_EXPR {
        let Some(inner) = node.children().last() else { break };
        node = unparen(inner);
    }
    node
}

/// Whether a comparison tests the result against the size so that a result equal to the
/// size counts as fitting: `r > size`, `size < r`, `r <= size` or `size >= r`.
fn wrong_test(
    comparison: SyntaxNode<'_>,
    is_result: impl Fn(SyntaxNode<'_>) -> bool,
    size: SyntaxNode<'_>,
) -> bool {
    let Some(op) = operation(comparison) else { return false };
    let same_size = |n: SyntaxNode<'_>| same_tokens(bare(n), bare(size));
    let kind = op.op();
    ((kind == GT || kind == LT_EQ) && is_result(op.left) && same_size(op.right))
        || ((kind == LT || kind == GT_EQ) && is_result(op.right) && same_size(op.left))
}

/// The local variable a value is stored in by an initializer or a plain assignment.
fn stored_in<'a>(scopes: &Scopes<'a>, value: SyntaxNode<'_>) -> Option<Decl<'a>> {
    let parent = value.parent()?;
    let decl = if parent.kind() == ASSIGN_EXPR && parent.child_token(EQ).is_some() {
        let op = operation(parent)?;
        if op.right != value {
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

/// The first comparison of the variable after the call that tests it wrongly against the
/// size, before the variable changes.
fn later_test<'a>(
    scopes: &Scopes<'_>,
    call: SyntaxNode<'a>,
    decl: Decl<'_>,
    size: SyntaxNode<'_>,
) -> Option<SyntaxNode<'a>> {
    let function = function_of(call)?;
    let after = call.text_range().end;
    for node in function.descendants().skip_while(|n| n.text_range().start < after) {
        let kind = node.kind();
        if (kind == ASSIGN_EXPR || kind == tx0_c::kind::PREFIX_EXPR || kind == tx0_c::kind::POSTFIX_EXPR)
            && node.first_child().is_some_and(|t| scopes.decl_of(t) == Some(decl))
            && changes(scopes, node, decl)
        {
            return None;
        }
        if kind == BINARY_EXPR && wrong_test(node, |x| scopes.decl_of(bare(x)) == Some(decl), size) {
            return Some(node);
        }
    }
    None
}
