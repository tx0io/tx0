use tx0_c::kind::{ARROW, BINARY_EXPR, FIELD_EXPR, MINUS, PREFIX_EXPR, RETURN_STMT, STAR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `return *(const int *)a - *(const int *)b;`: for values of opposite signs and large
/// magnitude the subtraction overflows, which is undefined, and in practice gives the
/// wrong sign, so the sort order is broken. `(x > y) - (x < y)` compares without
/// overflow.
///
/// The function must be defined in the file and passed to `qsort` or `bsearch` by name;
/// differences of values of type `char`, `short` or unsigned types narrower than `int` are
/// safe, and only differences whose operands are dereferences or fields count.
pub(crate) struct ComparatorSubtracts(RuleInfo);

impl ComparatorSubtracts {
    pub(crate) fn new() -> Self {
        Self(info(
            "comparator-subtracts",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-190"],
            "a comparison function given to `qsort` or `bsearch` returns the difference of two values, which can overflow",
        ))
    }
}

impl Default for ComparatorSubtracts {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComparatorSubtracts {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut comparators: Vec<&[u8]> = Vec::new();
        for call in Calls::named(cx, &[b"qsort", b"bsearch", b"qsort_r"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let index = if call.name() == b"bsearch" { 4 } else { 3 };
            if let Some(arg) =
                args.get(index).map(|a| unparen(*a)).filter(|a| a.kind() == tx0_c::kind::NAME_REF)
            {
                comparators.push(arg.text());
            }
        }
        if comparators.is_empty() {
            return;
        }
        let defs: Vec<_> = cx.nodes_of(tx0_c::kind::FUNCTION_DEF).collect();
        for def in defs {
            let Some((name, _)) = super::defined_name(def) else { continue };
            if !comparators.contains(&name.as_bytes()) {
                continue;
            }
            for stmt in def.descendants().filter(|n| n.kind() == RETURN_STMT) {
                let Some(value) = stmt.first_child().map(unparen) else { continue };
                let Some(op) = operation(value).filter(|o| value.kind() == BINARY_EXPR && o.op() == MINUS)
                else {
                    continue;
                };
                if !(read_through(op.left) && read_through(op.right)) || narrow(&scopes, op.left) {
                    continue;
                }
                cx.report(
                    value,
                    format!("`{name}` returns a difference, which overflows for distant values"),
                )
                .emit();
            }
        }
    }
}

/// Whether an expression reads a value through a pointer: `*p`, `p->x`, possibly cast.
fn read_through(expr: SyntaxNode<'_>) -> bool {
    let mut expr = unparen(expr);
    while expr.kind() == tx0_c::kind::CAST_EXPR {
        let Some(inner) = expr.children().last() else { return false };
        expr = unparen(inner);
    }
    (expr.kind() == PREFIX_EXPR && expr.first_token().is_some_and(|t| t.kind() == STAR))
        || (expr.kind() == FIELD_EXPR && expr.child_token(ARROW).is_some())
        || expr.kind() == tx0_c::kind::INDEX_EXPR
}

/// Whether the value is of a type narrower than `int`, whose difference cannot overflow.
fn narrow(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let text = expr.text();
    let small = [&b"char"[..], b"short", b"int8_t", b"int16_t", b"u8", b"u16", b"s8", b"s16", b"bool"];
    small.iter().any(|s| text.windows(s.len()).any(|w| w == *s))
        || crate::types::type_of(scopes, expr).is_some_and(|t| {
            t.derived.is_empty() && matches!(t.base, crate::types::Base::Char | crate::types::Base::Bool)
        })
}
