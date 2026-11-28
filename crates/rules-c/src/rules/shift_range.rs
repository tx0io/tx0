use tx0_c::kind::{
    ASSIGN_EXPR, BINARY_EXPR, GT2, GT2_EQ, INT_LITERAL, INT128_KW, LITERAL, LONG_KW, LT2, LT2_EQ, MINUS,
    PREFIX_EXPR, TYPEDEF_NAME,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::identical_operands::unevaluated;
use super::{as_written, info};
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{int_literal, literal_token, one_line, operation, unparen};
use crate::types::{Base, type_of};

/// `1 << 32`, `x >> -1`: shifting by a negative count, or by at least the width of the
/// promoted left operand, is undefined behavior, and on common processors gives the value
/// unchanged or zero rather than what was meant.
///
/// The count must be an integer literal. The width is taken where it is certain: 32 bits
/// for an `int` literal and for any declared type up to `int`, which is promoted to `int`,
/// 64 bits for `long` and `long long`, the widest they are anywhere, and for `size_t` and
/// the 64-bit types of `stdint.h`. A negative count is reported whatever the left operand.
pub(crate) struct ShiftRange(RuleInfo);

impl ShiftRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "shift-range",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a shift count is negative or not less than the width of the value",
        ))
    }
}

impl Default for ShiftRange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShiftRange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR, ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in crate::syntax::nodes_of_kinds(cx, &[BINARY_EXPR, ASSIGN_EXPR]) {
            let Some(op) = operation(expr) else { continue };
            if ![LT2, GT2, LT2_EQ, GT2_EQ].contains(&op.op()) {
                continue;
            }
            let Some(count) = count(op.right) else { continue };
            let problem = if count < 0 {
                format!("the shift count {count} is negative")
            } else {
                let Some(width) = width(&scopes, op.left) else { continue };
                if count < i128::from(width) {
                    continue;
                }
                let left = one_line(cx, op.left);
                format!("`{left}` has {width} bits, so shifting it by {count} is undefined")
            };
            if unevaluated(expr) || !as_written(&scopes, expr) {
                continue;
            }
            cx.report(expr, problem)
                .note("a shift by a negative count or by the width or more is undefined behavior")
                .emit();
        }
    }
}

/// The value of a shift count written as an integer literal, possibly negated.
fn count(expr: SyntaxNode<'_>) -> Option<i128> {
    let expr = unparen(expr);
    if expr.kind() == PREFIX_EXPR && expr.first_token().is_some_and(|t| t.kind() == MINUS) {
        return count(expr.first_child()?).filter(|v| *v > 0).map(|v| -v);
    }
    let token = literal_token(expr).filter(|t| t.kind() == INT_LITERAL)?;
    int_literal(token.text()).map(|(v, _, _)| i128::from(v))
}

/// The width in bits of the left operand after promotion, where it is certain.
fn width<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'a>) -> Option<u32> {
    let expr = unparen(expr);
    if expr.kind() == LITERAL {
        let token = literal_token(expr).filter(|t| t.kind() == INT_LITERAL)?;
        let (value, long, _) = int_literal(token.text())?;
        // An unsuffixed literal that fits in 32 bits is an `int` or `unsigned int`.
        return if long { Some(64) } else { u32::try_from(value).is_ok().then_some(32) };
    }
    let decl = scopes.decl_of(expr)?;
    let ty = type_of(scopes, expr)?;
    if !ty.derived.is_empty() || !matches!(ty.base, Base::Unsigned | Base::Signed | Base::Char | Base::Bool) {
        return None;
    }
    declared_width(scopes, &decl, 0)
}

/// The promoted width of a declared integer type, by its keywords or its type name.
fn declared_width(scopes: &Scopes<'_>, decl: &Decl<'_>, depth: u32) -> Option<u32> {
    if depth > 8 {
        return None;
    }
    let specifiers = decl.specifiers?;
    if let Some(name) = specifiers.child(TYPEDEF_NAME) {
        return match scopes.resolve(name) {
            Target::Decl(d) if d.kind == DeclKind::Typedef => declared_width(scopes, &d, depth + 1),
            Target::Unknown => standard_width(name.text()),
            _ => None,
        };
    }
    let kinds: Vec<_> = specifiers.child_tokens().map(tx0_syntax::SyntaxToken::kind).collect();
    if kinds.contains(&INT128_KW) {
        Some(128)
    } else if kinds.contains(&LONG_KW) {
        Some(64)
    } else {
        // `char`, `short`, `bool` and `int` are promoted to `int`, and `unsigned` or
        // `signed` alone is one.
        Some(32)
    }
}

fn standard_width(name: &[u8]) -> Option<u32> {
    match name {
        b"uint8_t" | b"int8_t" | b"uint16_t" | b"int16_t" | b"uint32_t" | b"int32_t" => Some(32),
        b"uint64_t" | b"int64_t" | b"size_t" | b"uintptr_t" | b"intptr_t" | b"ptrdiff_t" => Some(64),
        _ => None,
    }
}
