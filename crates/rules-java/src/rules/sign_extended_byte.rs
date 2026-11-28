use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARRAY_ACCESS, BINARY_EXPR, FIELD_ACCESS, NAME_REF};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::element_type;
use super::info;
use crate::scope::Scopes;
use crate::syntax::{one_line, operation, recovered, unparen};
use crate::types::{Type, type_of};

/// `(bytes[0] << 8) | bytes[1]` meant to join two bytes into one number, but a `byte` is
/// signed: promoted to `int`, a byte of 0x80 or more becomes negative, with all high bits
/// set, and the `|` overwrites the bits shifted in from the other byte. Each byte needs
/// `& 0xFF` before it is combined, as the promotion rules of the language specification
/// imply.
///
/// Reported is a `byte` variable or array element, without a mask, as an operand of `|`
/// whose other operand is or contains a left shift.
pub(crate) struct SignExtendedByte(RuleInfo);

impl SignExtendedByte {
    pub(crate) fn new() -> Self {
        Self(info(
            "sign-extended-byte",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a signed byte is combined with shifted bits without a mask, so its sign bits overwrite them",
        ))
    }
}

impl Default for SignExtendedByte {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SignExtendedByte {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "|" {
                continue;
            }
            for (operand, other) in [(op.left, op.right), (op.right, op.left)] {
                if is_byte(&scopes, operand) && shifts(other) && !recovered(expr) {
                    found.push(unparen(operand));
                }
            }
        }
        found.sort_by_key(|n| n.id());
        found.dedup();
        for operand in found {
            let text = one_line(cx, operand);
            cx.report(
                operand,
                format!("`{text}` is a signed byte; without `& 0xFF` its sign fills the high bits"),
            )
            .emit();
        }
    }
}

fn is_byte(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let ty = match expr.kind() {
        k if k == ARRAY_ACCESS => element_type(scopes, expr),
        k if k == NAME_REF || k == FIELD_ACCESS => type_of(scopes, expr),
        _ => None,
    };
    ty == Some(Type::Byte)
}

/// Whether an expression is a left shift, possibly in parentheses or inside another `|`.
fn shifts(expr: SyntaxNode<'_>) -> bool {
    let mut stack = vec![expr];
    while let Some(expr) = stack.pop() {
        let Some(op) = operation(unparen(expr)) else { continue };
        match op.operator {
            "<<" => return true,
            "|" => stack.extend([op.left, op.right]),
            _ => {}
        }
    }
    false
}
